# Native-library classes and instances — seed cases

Format: `../README.md`.
Spec: Chapter 49 §§2.2, 2.3, 4.1, 6, and 7.2 at exact Spec tips
`0d694832bba80f374105b2314039f87c69a07137` and
`f5d29bc80407511ee1b74538cad2bf8b60ea3281`; Chapter 33 §§3.2, 4, 5.3,
5.5.1; Chapter 39 §6.7.
Architect rulings: `evt_79p35a9mm2x6c`, `evt_1bfc07wey9bva`,
`evt_4ek9yjhjecebv`, `evt_6xhteqpycaadv`, and `evt_2myjzknj7604h`.
Spec-author handoffs: `evt_ajxrvy3dktd9`, `evt_6s3j05xbnjnza`,
`evt_5ek9fgts7nbac`, and `evt_5df8pd0a4k2jb`.
Spec-leader handoffs: `evt_7c8za35gncbb9` and `evt_d0kc5bbve86k`.

These are authored acceptance expectations, not execution evidence. The
live companion version is 7; version refusal is in
`seed-native-library-data-values.md`. Library fixtures carry complete v7
entry populations and matching hashes and request pins. The rows tagged
`(gated: LANG-NATIVE-LIBRARY-INSTANCES)` depend on automatic export of a
library's own instances. Other rows are complete in package A.

First-party provenance is the exact Spec tips and the cited rulings and
handoffs. No external references, `local/refs`, or copyleft material were
consulted. No tests, builds, official conformance-runner result, CI, or
landing is claimed.

## Class names and metadata

### runtime/native-library/class-entry-registers-public-class

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 4.1, 6, 7.2.
- given: L declares public class `Acts a` with fields `go` marked `proc`
  and `size` with no mark. The `go` field has effect row `[Console]`;
  `size` is pure. Request `Acts` with `--library`, and include the class
  declaration in a valid v7 companion. This fixture has no instance
  declared by L. In a second fixture, export public zero-field class
  `Marker`.
- expect: `Acts` is an export of the second table and its public name is
  bound to its checked class identity in the type table. The `class`
  content is exactly `u64be(2) enc("go") u64be(3) enc("size")
  u64be(0)` (46 content octets). `Marker` has class content `u64be(0)`.
  The consumer registers both as classes with their ordered fields; the
  record field table has neither class entry. `--library Acts` selects
  the public class and does not report "it is not declared `pub`".
- controls: Keep the class public and the checked declaration fixed. The
  fixture distinguishes a class entry from a record field-table entry.
  The class payload contains no field type or effect row; checked types
  and instance field rows retain those facts. The zero-field control
  distinguishes empty class content from an omitted class entry.
- why: A class is a type-table name, but its ordered field names and marks
  use the v7 `class` entry rather than the record field table.

### runtime/native-library/class-signature-exports-are-compiled-in-consumer

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6, 7.2.
- given: Use public class `Ord` from the catalog module in three
  source-equivalent exports: `ord_arg : Ord Bool → Bool`,
  `ord_in_holder : Holder (Ord Bool) → Bool` where public `Holder a` has a
  field of type `a`, and `make_ord : Int → Ord Bool` returning
  `Ord_instance_Bool`. L and C load `Core.Classes.LawfulClasses` and use
  matching v7 class and instance metadata; L need not republish the
  catalog's `Ord` name. `ord_arg` and `ord_in_holder` apply `leq` to
  `False` and `True`; `make_ord`'s returned dictionary is used the same
  way. The expected Boolean is `True`. Also export `plain : Int → Int` whose
  body calls a private constrained helper, so the class occurs only in its
  body and not `plain`'s declared type.
- expect: Each class-bearing export is placed in the second table with no
  native name, and its body is compiled in the consumer. The `Ord` class
  identity and its class entry agree with the catalog module; calls agree
  with source. Moving any one of these exports to the first table in an
  otherwise valid companion is refused at step 4 as an unsupported export
  shape. The body-only `plain` control remains admitted in the first table.
- controls: The same class declaration is held fixed across each pair;
  only whether its identity occurs in the export's declared type changes.
  A first-table mutation keeps the saved export fixed, supplies
  well-formed first-table fields, and recomputes its companion hash and
  request pin. No native-name derivation is asserted for this refused
  shape.
- why: A class in a first-table shape is refused from that table, but a
  transparent export with a class-bearing signature is not a producer
  refusal; it is compiled from its checked body in the second table.

### runtime/native-library/catalog-class-and-library-class-with-program-instance

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6, 7.2; §33 §5.3.
- given: In one fixture, L exports a function over catalog `Ord`, and C
  calls it with the catalog instance dictionary. In a second fixture, L
  exports its public `Shows` class and a function over it. C declares its
  own data type `ProgramCfg = MkProgramCfg` and an explicit
  `Shows ProgramCfg` instance. It then calls the function with that
  dictionary. L exports no instance of `Shows` in this case.
- expect: The function over `Ord` is compiled in the consumer and answers
  as from source. In the `Shows` fixture, the class is registered from the
  type table and the function compiled in the consumer; the call uses the
  program's instance and answers as from source. `--library Shows`
  selects the class, not an instance declaration with that name.
- controls: Source and library builds use the same program-owned
  `ProgramCfg` type and `Shows ProgramCfg` instance. No library-owned
  `Shows` instance is needed for either result.
- why: Class declarations and functions over classes cross as checked
  declarations, not as first-table native values.

## Version-7 instance metadata

### runtime/native-library/class-instance-kind-order-is-canonical

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 2.3, 6.
- given: L exports public class `ZClass` and an eligible own instance
  named `AInstance`; the class in the export type makes the instance
  automatically selected. Use a valid v7 declaration table with `class`
  and `effects` entries for `ZClass`, and `effects` and `instance` entries
  for `AInstance`. Choose stable symbols so the instance symbol sorts
  before the class symbol. Make independent variants that reverse the
  `class`/`effects` entries for `ZClass` and the `effects`/`instance`
  entries for `AInstance`; recompute and repin each companion.
- expect: The table sorted by canonical symbol and UTF-8 kind is accepted.
  Each reversed pair is refused at step 1 as an invalid companion/profile.
- controls: The malformed companion has a matching hash and request pin;
  no later check can mask the order refusal.
- why: V7 adds new declaration kinds but retains strict per-symbol kind
  order: `class` precedes `effects`, and `effects` precedes `instance`.

### runtime/native-library/instance-entry-roundtrip-and-head-tags

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 2.3, 6, 7.2.
- given: Use a class and instance declared in a loaded file module, not
  in the library's own source. For `Acts Bool`, the checked type states
  the head, the instance has no parameters, and field `go` has row
  `[Console]` while `size` has the empty row. Also prepare valid instances
  for a concrete head, a parameter head whose source name is `a`, and a
  class with no parameter. Choose stable symbols so one valid companion
  places its `instance` entry before its class entry in canonical symbol
  order. Include the required v7 `class`, `instance`, `effects`, and
  `module` entries. Make each v7 companion's envelope hash and pin match.
- expect: The `Acts Bool` instance content is exactly
  `u64be(0) u64be(0) u64be(2) u64be(1) enc("Console") u64be(0)`
  (55 content octets). The concrete head uses tag 0; the parameter head
  uses tag 1 followed by `enc("a")`; the class with no parameter uses
  tag 2. Each well-formed entry is admitted with its matching class,
  parameter count, and field rows. For each tag, a fresh fixture with a
  different recognized tag and correctly encoded replacement payload is
  refused at step 4 for a head-tag mismatch.
- controls: Recompute the hash and pin for every changed entry. Keep the
  checked type and all other metadata fixed, so step 1 accepts each
  mutation and step 4 is the distinguishing refusal.
- why: The checked type does not state all instance facts. The v7 entry
  binds the head form, parameter count, and per-field rows.

### runtime/native-library/instance-head-variable-name-selects-key

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 6; §33 §5.3.
- given: A file module declares public class `Tag` and its `instance Tag a`
  with head parameter named `a`. A consumer asks for `Tag a` and, in a
  separate otherwise identical program, `Tag b`. The v7 entry has parameter
  count 1, head tag 1, and `enc("a")`.
- expect: `Tag a` finds the imported instance; `Tag b` does not, matching
  the source-built controls. The type table and checked class identity are
  unchanged across the pair.
- controls: The class, instance body, module, and source text are fixed
  except for the head variable requested by `where`.
- why: A tag-1 head key uses the stated parameter name, not only its type
  or the class identity.

### runtime/native-library/instance-import-name-is-derived-from-symbol

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §2.3; §33 §§3.2, 4.
- given: In one fixture L declares public class `Tag`, public data type
  `Flag`, and `instance Tag Flag`; it exposes the class and type under
  public aliases `Shown` and `Ready`. In a separate file-module fixture,
  use public class `Tag` and `instance Tag a`, where `a` is not a type
  declaration and is the head's final symbol component. C requests each
  instance by its generated name.
- expect: The first name is `Tag_instance_Flag`, not
  `Shown_instance_Ready`. The second name is `Tag_instance_a`. Each
  request by the generated name resolves to its instance.
- controls: Keep checked symbols and instance declarations fixed while
  changing only public aliases. The generated name stays fixed; an
  alias-derived spelling does not bind the instance.
- why: Instance import names come from checked symbols, not from the
  public names by which their class and head are exposed.

### runtime/native-library/instance-parameter-count-includes-dictionary-parameter

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6, 7.2.
- given: In a loaded file module, use `class Two (a : Type) { ... }`,
  `class Odd (k : Two Int) { ... }`, and `instance Odd k`. The first
  argument of the checked instance type is the parameter `k`, although
  it is itself a class dictionary. Start with a v7 `instance` entry
  whose parameter count is 1 and whose head tag 1 names `k`.
- expect: The valid count is admitted. Raising the count to 2 is refused
  at step 4 because the checked type takes fewer arguments. Lowering it
  to 0 is refused at step 4 because the head is not one of the stated
  parameters.
- controls: Each changed companion has a recomputed hash and matching
  request pin; the source declaration and every other entry stay fixed.
- why: The stated parameter boundary is read from the companion, not
  inferred by treating a dictionary-typed parameter as a premise.

### runtime/native-library/class-and-instance-metadata-refusals

- promise class: durable invariant.
- spec: §49 §§2.2, 6, 7.2.
- given: Start each row from a valid v7 companion with the required
  `class`, `instance`, and `effects` populations for class and instance
  declarations in a loaded file module, not library-owned automatic
  instances. Make one change per fixture: remove a class field name and
  its mark while adjusting the encoded count; use mark `4`; attach a `class`
  entry to a non-class
  declaration or to a class with two parameters; exchange two class field
  marks while the program has loaded the declaring module; omit `Console`
  from an instance field's stated row even though its body reaches
  `Console`; use an instance field count different from its class; attach
  an `instance` entry to a non-instance declaration; or attach either
  entry outside the saved exports.
- expect: The removed class field is refused at step 4 for a class field
  count mismatch. The changed marks are refused at step 4 as disagreement
  with the existing class identity. The omitted field effect is refused
  at step 4 naming the reached effect. The false instance entry is
  refused at step 4 as an invalid instance entry. A class entry on a
  non-class or two-parameter class, a mismatched instance field count, and
  class or instance entries outside saved exports are refused at step 4. A
  repeated class
  field name or mark `4` is refused at step 1 as invalid encoding.
- controls: Each companion is independently re-pinned, and preceding
  checks remain valid. Valid class and instance entries are accepted.
- why: Encoding validity is distinct from agreement with the checked
  class or instance and from the effect rows the consumer must verify.

## Class and instance identity

### runtime/native-library/some-rank-disagreement-refuses

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2.
- given: Use the `1007` fixture with two builds of file module
  `Some.Rank`: the library body uses one declaration and the program
  loads a different declaration with the same saved identities. Keep
  their answers distinguishable. Pair it with a control in which both
  sides use the same module version.
- expect: The differing module declarations are refused at step 3 before
  link and the refusal names `Some.Rank`; the mixed `1007` result is not
  admitted.
  The equal-version control builds and answers as from source.
- controls: Keep the source and library exports fixed; vary only the
  declarations supplied by `Some.Rank`.
- why: A matching spelling or saved symbol does not authorize a second,
  different checked declaration for the same file-module identity.

### runtime/native-library/two-library-instance-conflict

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2.
- given: Two libraries supply distinct structure instances for the same
  catalog class and head from two distinct file-module origins, with
  matching `module` entries. Supply both libraries in request order; these
  are not library-owned automatic instances. Also use a property class whose
  first instance is already installed when a distinct instance with the same
  key arrives.
- expect: The second structure instance is refused at step 4, naming the
  class, head, and both origins. For the property class, keep the already
  selected instance rather than refusing or replacing it.
- controls: Two declarations that reuse the same checked identity are not
  a second instance. For the property-class control, distinguishable
  observations identify the already selected instance.
- why: Identity sharing is distinct from admitting a structurally
  different structure instance at the same class and head; a property
  class keeps its previously selected instance.

### runtime/native-library/module-population-includes-assumptions

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2.
- given: A library's saved closure reaches a postulate from file module
  `Some.Laws`. The v7 module population includes that assumption and the
  reach of its statement. In one pair, the program itself loads
  `Some.Laws`; in the other it does not. Make one case use an instance
  that rests on the postulate and another use only a theorem that rests on
  it. Add controls with a same-spelled, identity-distinct postulate and
  with the module supplied only by an earlier library.
- expect: When the program has loaded the declaring module, admission
  succeeds and the report records the assumption, not a proof. Without
  that module, step 3 refuses and names the assumption and module to
  import, including when only a theorem reaches it. Same spelling or
  supply only by an earlier library does not satisfy the rule.
- controls: The loaded-module and no-module cases differ only in that
  source module availability; the instance and theorem paths are
  separate witnesses.
- why: Assumption reuse is keyed by the checked identity of a module the
  program loaded, not by spelling or library transitivity.

### runtime/native-library/big-effect-walk-passes-unknown-rest

- promise class: discriminating.
- spec: §49 §§2.2, 4.1, 6, 7.2.
- given: In a hand-made checked-term fixture, pass `Proj2` of an unknown
  dictionary while a listed instance is passed on from a field. The only
  path to `Console` is in a remaining field of that listed instance.
- expect: The v7 effect walk follows the remaining field and finds
  `Console`; an export that omits it is refused. A version with
  `Console` in the export's own row is admitted.
- controls: In the mutation, ignore the rest of the unknown dictionary.
  The unchanged omission-of-`Console` assertion must then fail. No other
  path reaches the effect.
- why: Passing on the rest of an unknown dictionary requires following
  every remaining field of the listed instance.

### runtime/native-library/pair-constant-effectful-field-is-not-pure

- promise class: discriminating.
- spec: §49 §§6, 7.2.
- given: Use class `Acts a` with `go` a `proc` field carrying
  `[Console]` and a pure `size` field. Its `Acts Bool` instance has
  `go = say` and `size = 7`; its field rows are `[Console]` and empty.
  L defines the constant
  `both : (k : Int) × Acts Bool = (1, Acts_instance_Bool)` and exports
  `sly` with source form
  `pub fn sly (n : Int) : HostIO FullAccess (Result IOError Unit) =` and body
  `(both.2).go n`. Its own row omits `Console`. Keep all other v7
  entries, hashes, and pins valid.
- expect: The producer refuses `sly` at step 4, naming the reached
  `Console` effect (E0092). No companion is written.
- controls: An otherwise identical same-call fixture with `Console`
  stated in the export's own row is admitted. Keep the class, instance,
  and constant pair fixed.
- why: The read through a constant pair reaches `go`, not the field
  suggested by counting projections from the pair's root.

### runtime/native-library/pair-constant-pure-field-remains-admitted

- promise class: durable invariant.
- spec: §49 §6.
- given: Keep the same `Acts Bool` instance and constant `both`. Export a
  pure function whose body is `(both.2).size`; its own row is empty, and
  the instance's `go` and `size` rows are `[Console]` and empty,
  respectively. Keep the remaining v7 entries, hashes, and pins valid.
- expect: The producer admits the export, and the library consumer
  returns `7`, matching the source build.
- controls: Keep the pair and instance fixed; select `size` rather than
  `go`. The `Console`-effectful field is not reached by this read.
- why: A known-length pair read follows the pure field actually selected
  and does not conservatively count the effectful field.

## Module and source boundaries

### runtime/native-library/root-file-orphan-check-is-order-independent

- promise class: durable invariant.
- spec: §33 §5.3; §49 §§6, 7.2.
- given: `Some.A` defines class `C`; `Some.Z` defines no classes. The
  program root loads both and declares `instance C Bool`. Make two
  programs that differ only in which import is last.
- expect: Both programs refuse with `E0047`. Neither import order lets
  the root declaration inherit a module identity that evades the orphan
  check.
- controls: Both import orders are independently checked; all other
  source text is fixed.
- why: §33 §5.3 requires an orphan instance to be refused; changing the
  import order cannot change that source-level result.

### runtime/native-library/passed-on-proposition-note-names-introduction

- promise class: durable invariant.
- spec: §49 §§2.3, 7.2.
- given: File module `Some.Pr` declares public proposition `Proof` with
  introduction `Proof.intro`. L passes on or exports `Proof`; the program
  requests the library without importing `Some.Pr`.
- expect: The producer note names `Proof.intro` and says to import
  `Some.Pr`. The library alone does not expose the introduction. With
  `Some.Pr` imported, the consumer can use the source-visible
  introduction.
- controls: Keep the proposition and its checked identity fixed; vary
  only the source-module import.
- why: A library import brings the proposition name, not its
  introductions.

## Automatic library-instance exports

### runtime/native-library/library-instance-used-at-two-heads

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2; §33 §5.3.
- given: L exports public class `Shows` and a function over it, and
  declares its own `Shows Bool` instance. C declares its own data type
  `ProgramCfg = MkProgramCfg` and a program-owned `Shows ProgramCfg`
  instance. C calls the function using the automatically exported library
  instance and also uses its program-owned instance at another head.
- expect: Both calls answer as from source. The library instance is in the
  second table without a separate export request; the program instance
  remains the program's declaration.
- controls: The source build uses the same two instances at the same
  heads. `ProgramCfg` is declared by C, and the library fixture has no
  explicit request for its own instance.
- why: Type reach holds `Shows`, so the library's own eligible instance
  is automatically selected.

### runtime/native-library/instance-with-premise-resolves-at-list-head

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2.
- given: L exports public class `Shows` and a function whose type reaches
  it, then declares `Shows (List a) where Shows a`. The program uses the
  automatically exported instance at `List Int` and supplies its
  `Shows Int` premise.
- expect: The list instance is available without a separate export
  request, its premise resolves, and the call answers as from source.
- controls: The source build uses the same premise instance.
- why: A library-owned instance is added to the second table under the
  automatic-instance rule.

### runtime/native-library/transitive-instance-reaches-fixed-point

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: discriminating.
- spec: §49 §§2.3, 6, 7.2.
- given: L exports a root whose type reaches class `Outer`, but not class
  `Inner` or its head. L has an eligible `Outer Int` instance whose
  premise is `Inner Bool`, and an eligible `Inner Bool` instance. The
  second instance is reached only after adding the first instance's
  class, head, and premise to type reach.
- expect: Both instances are available without separate export requests,
  the premise resolves, and the call answers as from source. Selection
  and reach expansion continue until no new instance is added.
- controls: A one-pass selector is the mutation; it misses the newly
  reached `Inner Bool` instance and fails the source-equivalence row.
- why: Adding an instance expands reach and can make another library
  instance eligible.

### runtime/native-library/automatic-instance-visibility-and-omission

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 6, 7.2.
- given: In separate v7 fixtures, use a public class with a private head,
  a private class with a reached instance, and a public eligible instance
  that cannot be exported because it rests on an unproved law.
- expect: The public-class instance name is importable even though its
  head is private. The private-class instance's class and instance entries
  remain in the declaration table, but it gets no export binding or
  visibility note. The unexportable public instance remains in declaration
  metadata and is omitted with a note giving the reason and saying that the
  program finds no such instance through the library although it would from
  source.
- controls: The public class and private class cases differ only in class
  visibility. The unproved-law instance has a source-import control.
- why: An instance's name visibility follows its class. Automatic export
  omission is reported only for eligible public instances that cannot be
  reconstructed.

### runtime/native-library/library-import-provider-outcomes-match-source

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §§2.3, 6; §33 §5.5.1; §39 §6.7.
- given: File module `Some.Tags` defines public class `Tag` and its
  `Tag Bool` instance. L imports `Some.Tags`, exports the public class and
  a function with type `Int → Int where Tag Bool`, but its saved-export
  closure contains no `Tag Bool` instance. `Some.App` imports the class
  and function from L and calls the function with `where Tag Bool`.
  Compare L built from source and as a library. A second variant imports
  file module `Some.Other`, which imports `Some.Tags`, into the program
  but not into `Some.App`. A control imports `Some.Tags` directly into
  `Some.App`. In a separate reverse fixture, a property class has source
  providers in `Some.A` and `Some.B`; source lookup selects `Some.A` but
  reports `UnadmittedInstance` because the provider is not sole. The
  linked companion lists only the `Some.A` provider.
- expect: In the forward fixtures, source builds accept and answer as from
  source. With L as a library and no other program import bringing
  `Some.Tags`, `where Tag Bool` fails with `NoInstance`. If another
  program import brings `Some.Tags` but `Some.App` does not import it,
  the library build fails with `UnadmittedInstance`. A direct import into
  `Some.App` supplies the instance. In the reverse fixture, source lookup
  reports `UnadmittedInstance`; the library build resolves `where` and
  reports the same selected instance identity.
- controls: Keep the class, instance, saved files, and consumer body fixed
  in each source/library pair. The direct-import variant changes only the
  `where` module's provider import. The reverse pair observes provider
  identity as well as the pass/refusal difference.
- why: Source imports expose providers from imported modules; a library
  import uses only providers in its saved exports and dependency closure.

### runtime/native-library/public-instance-with-private-class-premise

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §§2.3, 6; §33 §§4, 5.4, 5.5.1; §39 §6.7.
- given: L declares public class `Outer`, private class `Inner`, and
  `instance Inner Bool`. It also declares public `instance Outer Int
  where Inner Bool`. An exported root reaches `Outer`. In one fixture no
  other saved export uses `Inner_instance_Bool`; in its twin an exported
  helper's body uses that private instance. C uses `where Outer Int`.
- expect: The public `Outer Int` instance is exported in both fixtures.
  The private `Inner Bool` instance has no export binding or visibility
  note. In the twin, it has declaration metadata because the helper's
  saved closure reaches it. Without the helper, `where Outer Int` fails
  with `NoInstance` for `Inner Bool`; with it, the private prerequisite
  is available through the saved closure and `where Outer Int` resolves.
- controls: Keep `Outer`, `Inner`, both instance declarations, and the
  consumer fixed. Only the helper that brings the private instance into
  the saved closure changes.
- why: Public-instance visibility follows `Outer`; its private-class
  prerequisite is not exported on its own, but may be brought by another
  saved-export root.

### runtime/native-library/file-module-record-reached-through-instance

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2.
- given: Provider library `ProviderB`'s saved exports contain an instance
  from a file module whose body reaches record `Point`, but its export
  types do not. Provider library `ProviderC` reaches the same `Point`
  through an export type. Import `ProviderB` before `ProviderC`; the
  program projects a named `Point` field.
- expect: C supplies the previously unknown ordered field names and the
  consumer reads the field by name. Both archives use the same checked
  file-module identity.
- controls: The `ProviderB`-before-`ProviderC` request is compared with a
  single-graph source build; keep the field names and checked declaration
  fixed. This is module-population coverage, not the package-B instance
  auto-export row.
- why: Instance and assumption roots extend the module population, while
  a later type reach can supply metadata that was previously unknown.

### runtime/native-library/no-parameter-class-is-registered

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6, 7.2; §33 §5.3.
- given: L declares public class `Cfg` with no parameter and exports a
  function over `Cfg`. C declares its own data type
  `ProgramCfg = MkProgramCfg` and supplies its program-owned
  `instance Cfg ProgramCfg` dictionary
  explicitly; L has no instance of `Cfg` in its own source.
- expect: The type table binds `Cfg`, the class entry supplies its fields,
  and the function is compiled in the consumer. The call agrees with the
  source build.
- controls: The same program-owned `ProgramCfg` type and dictionary are
  used in the source and library builds; no library-owned instance is
  needed.
- why: A class without a parameter is still a class type and can appear in
  a second-table function signature.

### runtime/native-library/no-parameter-class-instance-head-tag-two

(gated: LANG-NATIVE-LIBRARY-INSTANCES)

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 6, 7.2; §33 §5.3.
- given: Extend the preceding `Cfg` fixture with L's own data type
  `LibraryCfg = MkLibraryCfg` and `instance Cfg LibraryCfg`. The v7
  instance entry has head tag 2 because `Cfg` has no parameter.
- expect: The class and function remain available, and the program-owned
  `Cfg ProgramCfg` control still calls the function. The tag-2 library
  instance is not installed in either instance map; `where Cfg LibraryCfg`
  does not find it. The producer note says the program finds no such
  instance through the library although it would from source.
- controls: The preceding `Cfg ProgramCfg` instance stays as the positive
  control for the function call. The source build finds `Cfg LibraryCfg`;
  only that library-owned instance and its head type are added.
- why: The checked type of a class without a parameter does not state the
  source head needed to install an instance key.

## Mutation obligations

These are authored mutation obligations, not executed mutant results.
Each mutation must fail the row named here; it is not enough for an
unrelated admission or source check to fail.

- `class-entry-registers-public-class`: change the class mark encoding or
  omit class registration; the exact content and name-binding assertions
  must fail.
- `instance-entry-roundtrip-and-head-tags`: substitute a recognized but
  incorrect head tag; the step-4 wrong-head-tag assertion must fail.
- `instance-parameter-count-includes-dictionary-parameter`: omit the
  parameter count or count the dictionary parameter as a premise; the
  raised/lowered count refusals must fail.
- `class-and-instance-metadata-refusals`: ignore class marks, omit
  instance field rows, or accept an instance entry on a non-instance;
  each named step-4 assertion must fail.
- `module-population-includes-assumptions`: leave assumptions out of
  module reach or compare them by spelling; the loaded-module positive
  and same-spelled negative controls must fail.
- `big-effect-walk-passes-unknown-rest`: ignore the rest of the unknown
  dictionary; the `Console` reach assertion must fail.
- `pair-constant-effectful-field-is-not-pure`: count the field from the
  pair root; the missing-`Console` refusal must fail.
- `pair-constant-pure-field-remains-admitted`: follow the wrong field for
  a known-length pair read; the pure admission must fail.
- `transitive-instance-reaches-fixed-point` (gated:
  `LANG-NATIVE-LIBRARY-INSTANCES`): select instances only once; the
  `Inner Bool` reach fails.
- `automatic-instance-visibility-and-omission` (gated:
  `LANG-NATIVE-LIBRARY-INSTANCES`): export a private-class instance name
  or omit the required public-instance consequence note; the corresponding
  source visibility or note assertion fails.
- `instance-import-name-is-derived-from-symbol` (gated:
  `LANG-NATIVE-LIBRARY-INSTANCES`): derive the import name from public
  aliases instead of checked symbols; the alias control fails.
- `library-import-provider-outcomes-match-source` (gated:
  `LANG-NATIVE-LIBRARY-INSTANCES`): treat every imported module as a
  direct provider for the `where` module; the `NoInstance`/
  `UnadmittedInstance` pair fails.
- `public-instance-with-private-class-premise` (gated:
  `LANG-NATIVE-LIBRARY-INSTANCES`): export the private prerequisite's
  instance name or omit it from the helper's saved closure; the visibility
  or resolution pair fails.

## Provenance and evidence boundary

The seed is grounded in the exact Spec tips
`0d694832bba80f374105b2314039f87c69a07137` and
`f5d29bc80407511ee1b74538cad2bf8b60ea3281`, the Architect rulings, and the
first-party Spec-author and Spec-leader handoffs cited above. The conformance
cases are authored expectations; no tests, builds, reference implementations,
CI, or landing are claimed. No external references or `local/refs` were
consulted.
