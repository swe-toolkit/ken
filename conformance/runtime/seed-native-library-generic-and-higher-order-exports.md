# Generic and higher-order native-library export cases

Format: `../README.md`.
Spec: Chapter 49 §§1–7.4; Chapter 46 §1.3; Chapter 33 §§1, 4–6 at
exact Spec tip `a145116f25a271ee291c6b9d9e99ede211090dc0`.
Architect rulings: `evt_76dsgfq2q9f9b` and `evt_2v992m3g4ewy`; four-change
review delta: `evt_45vjd76fcsb62`.

This seed covers companion version 8, exports compiled in the consumer,
second-table ordering and cross-table identity, name reach from either
export table, effect-row metadata, the §7 observations, and the named
producer refusals. Valid v8 fixtures include the complete declaration
entries required for their exports and reached declarations unless a case
changes them. The saved-export format remains v0 and the native-name scheme
remains 2. Earlier product tests recorded below do not exercise v8
class/instance declaration-table behavior; no v8 execution result is claimed.

The nonempty-level-parameter producer refusal is unpinned here. No source
input to the library builder reaches that state: 32's written levels are
naturals, and the source declaration path admits definitions with an empty
level-parameter list. An explicit `Type 1` or a type parameter is not a
witness for a nonempty `level_params` list. The separate §6 step-4 consumer
check is included below as a hand-constructed saved-export case; it has no
source-level producer program.

## AC-1: a consumer compiles the second-table bodies

### runtime/native-library/generic-and-higher-order-exports-run

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 4.1, 6, 7.1.
- given: L exports first-table `inc : Int → Int` and second-table
  `second (a : Type) (n : Int) (x : a) (y : a) : a`,
  `count (a : Type) (xs : List a) : Int`, `twice (f : Int → Int)
  (n : Int) : Int`, and `over (a : Type) (f : a → Int) (x : a) : Int`.
  `second` returns `y`, `count` returns the list length, `twice` applies
  `f` twice, and `over` returns `inc (f x)`. C uses these at `Int`,
  `String`, a record type, `List`, and a function type; it calls `twice`
  with a local lambda and compares with the same program built against L's
  source.
- expect: `inc` is in the first export table; the other four are in the
  second, with saved-export digests and fixities but no native names. For
  inputs `5` and `9223372036854775808`, the library build returns the same
  outputs as the corresponding single-graph source build.
- why: generic and higher-order exports can be compiled from their checked
  saved bodies, while an admitted plain export stays linked from the
  archive.

### runtime/native-library/partial-application-fault-before-unused-function-value

- promise class: durable invariant.
- spec: §49 §§4.1, 6 at exact Spec tip
  `ff2488b6e8a77e94f062269323cbf3b3eb547042`; `42 §2`, §3.2; `18a §5.2`;
  `45 §4`.
- given: L exports `midway (x : Int) : Int → Int`, with checked body
  `λx. let q : Int = div_int 12 x in λy. q`. Build L as a valid v8
  library. C imports `midway` and evaluates `let unused : Int → Int =
  midway x in 7`; the binding is strict and `unused` is never applied.
  Compare the separate-library consumer with the same source-linked
  program, using `x = 0` and `x = 3`.
- expect: `midway` is in the second export table and has no native name.
  With `x = 0`, both paths report a runtime division-by-zero fault while
  evaluating `midway 0`; the consumer never applies the `Int → Int` result.
  With `x = 3`, both complete and return `7`, without applying that result.
  A build refusal or an unrelated runtime fault is not a pass.
- why: the checked body computes after its first lambda but before its
  second, so §49 places it in the second table. Strict application must
  evaluate that computation before returning the inner function value;
  delaying it until that value is called would miss the fault. The
  nonzero control rejects an unconditional trap.

### runtime/native-library/generic-body-calls-linked-first-table-export

- promise class: discriminating.
- spec: §49 §§3, 6, 7.1.
- given: L exports first-table `inc (n : Int) : Int = n + 1` and
  second-table `over (a : Type) (f : a → Int) (x : a) : Int =
  inc (f x)`. C returns
  `add_int (mul_int (inc n) (1000 : Int)) (over Int (λx. x) n)` for
  input `5`, both with the library and with L's source. In an isolated
  relink control, replace only the library adapter behind `inc` with one
  that returns `n + 2`; keep C's object and runtime support unchanged.
- expect: the ordinary linked and source builds return `6006`. The
  relink control returns `7007`.
- why: the body compiled in C must call the linked first-table adapter.
  A local copy of `inc` or an ignored linked call would leave the control
  at `6006`.

### runtime/native-library/other-second-table-export-kinds-run

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 4.1, 6, 7.3, 7.4.
- given: L exports `limit : Int`, `known : List Int`, theorem `same`,
  `sure` with an ordinary proof argument, `wrap` over `F : Type → Type`,
  `holds` with `P : Int → Prop`, `drive` over data family `Machine a`
  with a function-valued field, `apply` over record `Ops` with a
  function-valued field, `left` over applied pair `Two a`, `of_float`
  with a `Float` argument, and `infixr 5 <->` with type
  `(Int → Int) → Int → Int`. C
  uses each in one `answer` program, constructing `Machine` and `Ops`
  values locally. `limit` is `9`; `known` is the one-element list `[4]`;
  `same` proves reflexivity; `sure` returns its `Int` argument; `wrap` applies
  its type-level function; `holds` returns its argument after the predicate
  proof; `drive` and `apply` call their function fields; `left` projects the
  first pair field; `of_float` ignores its `Float`; `<->` applies its first
  function operand to its second. The right-associative chain
  `(λx. add_int x (1 : Int)) <-> (λx. mul_int x (2 : Int)) <-> (3 : Int)`
  returns `7`. Compare linked and single-graph builds for inputs `5` and
  `9223372036854775808`.
- expect: each export is in the second table and has no native name. For
  inputs `5` and `9223372036854775808`, both the library and source builds
  return `9432675187` for each input. The record and data-family values are
  constructed in C; no value of a second-table export crosses the archive
  boundary.
- why: constants, theorems, proof arguments, type-level functions, and
  higher-order shapes are compiled from re-admitted bodies when the first
  table cannot state their callable shapes. A function field is likewise
  not a first-table shape, but it is not by itself a producer refusal.

### runtime/native-library/second-table-record-reaches-names-and-fields

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 4.1, 6, 7.4.
- given: L declares public record `Point { x : Int, y : Int }` and
  exports only second-table `pick (a : Type) (f : Point → a) (n : Int) : a`,
  whose body applies `f` to a constructed `Point`. C imports `Point` and
  `pick`, constructs a `Point`, projects both fields, and also applies
  the export to a locally constructed `Point`. Compare with the
  single-graph source build.
- expect: the type table contains `Point`; the field table contains its
  ordered names `x`, `y`. Both programs build and the linked output matches
  the single-graph source output.
- why: `Point` is reached only from the second-table export's declared
  type. Starting type- and field-table reach only from first-table roots
  would make the consumer's name or field use fail.

### runtime/native-library/helper-modules-stay-package-local

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6, 7.4; §33 §§3, 4.
- given: L, M, and C each define an inline module named `Util` in their own
  source. Each module has a different `step` function and a data family whose
  constructor order differs from the other two. Each `step` adds its module's
  own constant.
  L and M export generic functions that use their own `Util`; C also uses
  its own module. Build both libraries and
  compare the linked program with the corresponding source build.
- expect: every side retains its own `Util` declarations and constructor
  order. For each input, the linked program's output matches the
  corresponding single-graph source build.
- why: consumer-compiled bodies use the declaration identities in their
  saved closures, not a same-spelled module from another package.

## Companion version 8 and second-table validation

### runtime/native-library/second-table-order-is-canonical-symbol-bytes

- promise class: normative compatibility vector.
- spec: §49 §§2, 2.2, 6, 7.2; §46 §5.1.
- given: construct a valid version-8 companion with first-table `inc` and
  second-table exports `zz` and `aaa`. Their stable symbols have the same
  prefix and final components of lengths two and three bytes. Derive the
  companion hash from the table encoded in the order of their
  `canonical_symbol_bytes`; use that digest as the request pin. For the
  refusal, exchange only the two second-table entries, recompute the
  companion hash, and use the new digest as the request pin. Keep both
  saved exports, their digests, fixities, archive, and all other fields
  unchanged.
- expect: the valid table orders `zz` before `aaa`, although their
  printed names order `aaa` before `zz`. Its pinned consumer build is
  accepted. The exchanged table is refused at step 1 specifically for
  violating the second-table `canonical_symbol_bytes` order; its
  recomputed hash and request pin match, so the refusal is not a stale
  hash or pin mismatch.
- why: the byte-encoded component length precedes its content in the
  canonical symbol encoding. Unequal-length final components distinguish
  that order from sorting the printed symbols.

### runtime/native-library/second-table-symbols-are-unique-across-tables

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: start from an accepted version-8 companion with `inc` in the
  first table and a distinct second-table export. For the refusal, add
  the same `inc` symbol and public name to the second table, preserve
  canonical table ordering, recompute `companion_hash`, and pin the new
  digest. Keep every saved-export file and digest valid.
- expect: the control is accepted. The duplicate is refused at step 1
  for cross-table symbol or public-name duplication, not for a stale
  hash, pin, or saved-export digest.
- why: an export has one table placement; duplicating it cannot turn a
  first-table native binding into a second-table compiled body.

### runtime/native-library/first-table-shape-in-second-table-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 4.1, 6, 7.2.
- given: start from an accepted version-8 companion with `inc : Int → Int`
  in the first table and matching saved export, archive, hash, and pin.
  For the refusal, move `inc` to the second table, keep its saved export
  and digest, recompute `companion_hash`, and use that digest as the
  request pin. Keep second-table order canonical and every other check
  valid.
- expect: the original companion is accepted and its program returns
  the linked result. The moved entry is refused at step 4 as an
  unsupported export shape because `Int → Int` is admitted by the first
  table. The valid new hash and pin ensure this is not a step-1 refusal.
- why: the second table is not an alternate way to omit a native name
  from an otherwise admitted shape.

### runtime/native-library/consumer-rejects-level-polymorphic-second-entry

- promise class: durable invariant.
- spec: §49 §§4.1, 6; §46 §1.3; §12 §4.
- given: L exports first-table `inc : Int → Int` and second-table
  `zz (a : Type) (n : Int) (x : a) : Int`. Hand-construct two valid
  saved exports for `zz` with identical checked body and type; one has
  empty `level_params`, the other a nonempty list. For each, update the
  saved-export digest, companion hash, and request pin. C calls
  `zz Int (inc n) n`.
- expect: the empty-level control passes step 4 and the program runs. The
  nonempty-level entry is refused at step 4 as an unsupported export shape.
- why: the consumer's rule is explicit even though the source producer
  has no input that creates nonempty level parameters. This case tests
  the consumer boundary, not producer source syntax.

### runtime/native-library/big-follows-only-reached-class-field

- promise class: durable invariant.
- spec: §33 §5.2; §36 §§1.1, 1.4; §49 §§2.2, 4.1, 6, 7.2.
- given: `big : Int → Int` passes a dictionary of private class `Acts`
  to `size_of`, whose body reads only its pure `size` field; `go` has a
  `Console` row. `big` states an empty own row. Its v8 companion includes
  the `Acts` class entry with the released row `[Console]` for `go` and an
  empty row for `size`, plus the matching `Acts Bool` instance entry. Its
  twin binds `const alias : Acts Bool = Acts_instance_Bool` and calls
  `(alias).go n` without stating `Console`. Also supply a `wide` control
  whose stated row is a strict superset of the effects its body reaches.
- expect: `big` is admitted in the first table and agrees with the source
  build. Source checking refuses the alias-go twin with `E0038` before a
  companion is written; this is not a producer-refusal case. The `wide`
  control builds.
- controls: `big` reads only `size` and remains accepted with an empty row;
  the same class value's named `go` read is the source-refused twin. The
  wide row shows that an over-approximation remains valid.
- why: a named read releases the row of that field's declared type. The
  source check reaches `go`'s `Console` row even though `big` only reads
  `size`; the producer is not asked to validate the refused twin.

## Producer refusals by name

### runtime/native-library/producer-refusals-have-positive-controls

- promise class: durable invariant.
- spec: §49 §§4.1, 6; §33 §§1, 4; §36 §§1.1, 1.4.
- given: use a fresh library fixture for each requested export. Pair
  each refused export with a positive control that removes just its
  refusal condition and whose source and library consumer program
  builds. Cover these declared reasons:
  - A declaration with no body, such as a public data family requested
    as a callable export; the control exports a function with a body
    that returns a value of that family.
  - A function with a `Console`-row function argument in its type and no
    own effects; its second-table placement is due to shape, not the row.
  - A function with a `requires` clause; the control has the same
    callable body without that clause.
  - A function whose result is a type; the control returns an ordinary
    value from the same type-parameterized inputs.
- expect: each ineligible export is refused under its named reason:
  `it has no body`, "it has a `requires` clause", or `its result is a type`.
  Other positive controls build and their programs answer as the source
  build. The row-in-type function is in the second table because of its
  callable shape; it does not trigger an own-row refusal. The `big` source
  row is covered above; the separate `Quiet` archive-walk sentinel and class
  signatures are covered in `seed-native-library-classes-and-instances.md`.
- why: a second-table body is useful only when the saved declaration
  contains enough information for the consumer to compile the same
  source-visible function.

### runtime/native-library/producer-row-variable-refused

- promise class: durable invariant.
- spec: §49 §2.2; §36 §§1.5.1–1.5.2.
- given: L exports row-polymorphic `traverse` with argument
  `(f : a →[e] b)`, input `(xs : List a)`, result `List b`, and row
  `visits [e]`. The same implicit `e` occurs in the argument and declared
  row.
- expect: the producer refuses before writing a v8 companion because the
  `effects` entry would contain row variable `e`. No v8 companion is emitted.
- why: the declaration-table encoding records concrete effect labels, not
  a row variable.

## Trust report

### runtime/native-library/trust-report-distinguishes-linked-and-compiled

- promise class: durable invariant.
- spec: §49 §§6, 7.3.
- given: build a program with one first-table export and one used
  second-table export. Read its consumer trust report.
- expect: the checked-package facts lane gives one line per export:
  the first-table export is `linked from the library`, and the
  second-table export is `compiled here from its checked body`. The
  tested native behavior lane includes the linked export, not the
  locally compiled second-table body.
- why: successful admission does not promote a consumer-compiled body
  into the tested native behavior lane.

## Producer input gap

The §4.1 producer refusal `it is polymorphic` for a nonempty
`level_params` list has no source-level witness at this profile. The
source grammar spells numeric levels, not level variables; the source
producer admits definitions with an empty level-parameter list. The
case above for a hand-built saved export exercises only the consumer's
step-4 check. No producer refusal result is claimed for this unreachable
source state.

## Provenance

First-party provenance includes the earlier Chapter 49 text at exact tip
`52a2bb8ce7fe3db3b50908a4362a5ab073c38816`, the generic-export ruling
`evt_76dsgfq2q9f9b`, its four-change child approval `evt_45vjd76fcsb62`,
and current Chapter 49 and Chapter 33/39 text at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`. The v8 class-field row follows
`evt_8gz0xzty31f4`; the retained cross-class coercion gap is from
`evt_1072026xyynj7`. No external references, `local/refs`, or copyleft
material were consulted.

CV ran targeted local program tests at runtime code tip `f7215dc8b`:
`rt_native_library_checked_exports` passed 7 named tests. The named emitter
case
`an_export_of_another_shape_is_refused_and_nothing_is_written`
passed 1/1; the data-values case
`a_program_refuses_a_shape_that_no_library_has` passed 1/1. The selected
test functions are unchanged at base `6fe995c52`; its only delta in the
checked-exports test file removes the unselected catalog-module test. The
emitter and data-values test files are unchanged. These are product-test
runs, not an official conformance-runner result, CI, publication, or landing
claim. CV did not run the hand-constructed nonempty-level consumer case; it
has no source program.

Checks: 4 fired: no source-level input reaches nonempty `level_params`; the
producer row is left unpinned. 6 fired: the `answer` fixture has exactly
11 second-table exports, all named and used. 8 fired: the exchanged-order
case recomputes the companion hash and pin; the refusal names the ordering
failure and the valid table is emitted in canonical order. 9 fired: `zz`
and `aaa` share their symbol prefix but have unequal-length final
components, reversing printed and canonical-byte order.
