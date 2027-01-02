# CheckedCorePackage profiles

> Status: **DRAFT** (NC1). Profile 1 is `CheckedCorePackage v0`. Normative
> for the stable post-elaboration, kernel-admitted input consumed by the Rust
> bootstrap compiler. It defines the semantic artifact boundary before
> erasure/runtime IR. It does not define native backend lowering, runtime IR,
> ABI, layout, or compiler verification.

## 1. Boundary

`CheckedCorePackage v0` is the package-shaped image of checked core and its
compiler-relevant metadata after elaboration and kernel admission:

```mermaid
flowchart LR
    surface["surface Ken"] --> elaborator["elaborator"]
    elaborator --> kernel["kernel admission"]
    kernel --> package["CheckedCorePackage v0"]
    package --> erasure["erasure and runtime IR"]
```

The compiler's semantic input is the package, not raw surface Ken. Source text,
source hashes, spans, and module paths may travel for diagnostics and
provenance, but the compiler must not need raw source bytes to determine the
meaning of any declaration, metadata entry, obligation, assumption, or trust
delta.

"Checked" means every semantic declaration has already passed the existing
kernel admission path, or is re-checkable by the existing kernel when loaded
from a serialized package. The package emitter and validator add no kernel rule,
prove no new theorem, and do not expand the type-soundness TCB. A bad package
reader may reject or miscompile; it cannot make an unchecked term into a Ken
proof unless the kernel itself admits that term.

The package's semantic contract is distinct from its wire profile. A profile
fixes its kind, major version, canonical bytes, and fingerprint types; it
must preserve the authority and coverage rules of this chapter. Profile 1
uses the existing kind and `version = 0`; the number 1 is a profile label,
not a new wire value.

### 1.1 NC4 Emitter and Validator

NC4 adds the first elaborator-side emitter for `CheckedCorePackage v0`. The
emitter is an untrusted package projection over already-admitted checked core
and NC1-NC3 metadata. It adds no kernel admission rule and performs no erasure,
runtime IR construction, ABI/layout selection, Cranelift lowering, native
backend lowering, or compiler verification.

An emitted package carries the required header, explicit `version = 0`,
canonical semantic inputs, artifact/provenance inputs, `core_semantic_hash`, and
`artifact_hash`. The validator checks the header before semantic use, rejects
unsupported or missing versions, checks stable-symbol closure for package
sections, recomputes the hashes, and enforces that compiler-relevant symbols
have explicit lowerability metadata.

The header `dependency_semantic_hashes` and the semantic
`dependency_semantic_hashes` input are the same dependency closure, recorded in
both lanes for envelope inspection and semantic hashing. A validator must reject
packages where those maps differ.

If the current emitter cannot populate compiler-relevant metadata for a checked
symbol, it must materialize an explicit blocking unsupported entry and
lowerability status instead of silently omitting the field. A target consumer
whose closure reaches that entry rejects before erasure/runtime IR. A consumer
of a valid emitted package must be able to validate and inspect the checked-core
artifact without reading raw surface source bytes.

### 1.2 Checked Body Views

A checked-core body view is an untrusted projection over a valid
`CheckedCorePackage v0` plus the exact target closure selected for a later
compiler stage. It is not a new authority lane: before exposing a declaration
body, the view must validate package identity, semantic hash, artifact hash,
target membership, and selected-closure membership against the package.

Structured constructor and match views may expose constructor references and
supported eliminator shape only from canonical package declaration bytes and
package data metadata. Constructor identity is package-bound by the stable
constructor symbol, parent family symbol, arity, target-index count, recursive
positions, and lowerability metadata already carried in the package.

Structured record/Sigma views may expose pair construction and field projection
only when package facts identify the record/Sigma head and field order/status.
Runtime fields are exposed as executable subterms. Erased law/proof fields are
carried as opaque checked-core bytes and must not become runtime values through
projection. Projection views bind the projected field to the package
`RecordSigmaMetadata` / `FieldMetadata` entry that justifies its position,
name, checked field type symbol, and runtime status.

Structured primitive views may expose primitive literals and primitive
applications only when the stable primitive symbol, primitive-registry
reference, reduction class, lowerability, and partiality evidence agree with
`PrimitiveMetadata`. Literal declarations use the literal reduction class; op
references become explicit primitive application shapes with package-facing
registry identity. Checked-partial and trusted-partial primitives must name the
package obligation or assumption that justifies their trap-capable runtime
contract.

Structured recursion views may expose recursive declaration references only
when the referenced declaration is in the selected closure and package
`RecursionMetadata` places the owner and referenced declaration in an accepted
structural or size-change group. The view carries the group symbol, members,
admission face, SCC index, level arguments, and lowerability status. Rejected,
non-recursive, missing, or non-lowerable recursion metadata must block the body
view before runtime IR.

Structured imported-declaration views may expose checked-core dependency calls
only as a pair of the imported stable declaration symbol and the exact
dependency identity that owns it. The package records imported declaration
references separately from raw module paths: each imported declaration symbol
maps to a dependency symbol, and that dependency symbol must have a matching
entry in `dependency_semantic_hashes` in both the package and selected closure.
The dependency semantic hash, not a package/module path string, is the authority
for the import edge.

Structured dictionary views may expose runtime dictionary fields only when
`ClassInstanceMetadata` marks them as runtime fields. Law and proof fields stay
erased checked-core bytes in the body view and remain visible in reports; they
must not become runtime values. A dictionary field classified as both runtime
and law/proof, or a field classification that does not match the package field
order, is a blocking package-view error.

A body view must fail closed, with stable report lanes, when package facts do
not justify the requested structure. In particular, stale constructor identity,
missing branch data, unsupported dependent motives, unsupported proof-only
matches, unsupported eliminator shapes, unsupported dependent field shapes,
non-executable erased-field projection, stale field identity/order, unsupported
record/projection shapes, stale primitive metadata, unsupported primitive names,
host-dependent primitive attempts, primitive partiality without package
obligation/assumption evidence, unsupported recursive shapes, stale or missing
dependency identity, non-executable dictionary field use, stale dictionary
field selection, and impossible-branch use without package evidence are loud
rejects before erasure/runtime IR. This section does not define runtime IR,
evaluator behavior, ABI/layout, native backend lowering, coverage changes, or a
raw-source fallback.

### 1.3 Saved export, version 0

A saved export is a separate artifact: one root and its checked declaration
closure, sufficient for re-admission without the source. It is not a
`CheckedCorePackage`, a checked body view, or a serialization of package
metadata. This section does not change the package encoder or §3.1's
fingerprints. The expected digest of a saved export is the 32 bytes of
SHA-256 over the **entire file**, from kind through the last group. The
caller supplies the expected digest separately. The root's declaration
bytes alone name dependencies but do not bind their contents. Digest
matching is neither a signature nor a substitute for re-admission.

#### Octets and names

All numerals below are unsigned 64-bit big-endian fields unless stated
otherwise. A blob is its octet length followed by its octets; a string
or tag is a blob of UTF-8 octets. A list is its entry count followed by
its entries without separators. A symbol is the tag `symbol`, the
namespace string, then the list of component strings. Namespace strings
are `decl`, `ctor`, `prim`, `module`, `meta`, `obl`, `assume`, `dep`, and
`unsupported`. Symbol order is namespace order as just listed, then
lexicographic order of component sequences using UTF-8 octet order for
strings (a proper prefix comes first). This is not sorting by the symbol's
length-prefixed encoding. Local `GlobalId` numbers do not enter the file.

The writer uses §3.2's declaration and constructor names, without the
native primitive-symbol substitution. Its package component starts at
`source`. It uses the captured pre-source spelling for prelude identities
and the least current spelling for other named identities. A declaration
without a spelling, or a source declaration displaced by a pre-source
symbol, uses its recorded owner and owner-local ordinal (`owner#ordinal`).
Split a declaration spelling on dots and omit empty parts. A constructor
extends the family's components by its scoped leaf, otherwise its selected
spelling, otherwise `ctor_` followed by its zero-based constructor position.
The writer reserves pre-source names first and refuses duplicate declaration
or constructor symbols. It then replaces the first component with `prelude`
for identities in the pre-source snapshot. Prelude operation declarations
use distinct names, not a shared primitive registry spelling.

For a declaration brought into the producer's environment by importing
library `L` (49 §6), use the saved symbol in `L`'s own file, inserting one
component `library:L` immediately after `source`. For example,
`source::plan` becomes `source::library:L::plan`. `L` is the full dotted
module path in that one component. Apply the same rule to constructors
and generated support declarations. The `library:` component is reserved
for saved names; it is not source spelling. Use the recorded saved
symbol, not the consumer's import spelling or a newly assigned ordinal.
An import that reuses a declaration from a file module or another library
retains the declaration's existing name. Literal names are unchanged.
This naming rule does not change checked package symbols (§3.2), the
saved-export version, or the file layout. The file still records the
whole checked closure, including declarations named this way.

#### File layout

The file is, in order:

1. The string `KenSavedExport`, the version `0`, and the root symbol.
2. The tag `prelude` and a list, strictly sorted by symbol, of pairs:
   declaration symbol and a blob of 32 digest octets. Each digest is
   SHA-256 of that declaration's canonical bytes in the saved naming scheme.
   Reached prelude support families have their own entries. Prelude literals
   do not appear in this section.
3. The tag `literals` and a list of entries: type symbol, kind string, and
   value blob. Entries are strictly sorted by their **derived** symbols,
   not type symbols alone. Reached prelude literals also appear here.
4. The tag `groups` and a list of source declaration groups in dependency
   order. The group encodings are below. Nothing follows the last group.

A group begins with a tag and has the following fields after it:

| Tag | Fields in order |
|---|---|
| `data` | The host inductive declaration as a blob, then a list of support families. Each support entry is its parameter position, sort tag `type` or `omega`, and inductive declaration blob. |
| `postulate` | One opaque declaration blob. |
| `definitions` | Two lists of transparent declaration blobs, companions then members. Each list is strictly sorted by declaration symbol; members is nonempty. |

Prelude entry names and source declaration names must be in `decl`, with
at least two components and the matching first component (`prelude` or
`source`). For a source inductive, each constructor name must be in `ctor`
and have exactly the family components followed by one leaf. Declaration
and constructor names introduced by the sections may not repeat. No group
holds a primitive declaration.

The writer follows the root's declaration dependencies as described under
Reach below. For source groups it emits strongly connected components,
dependencies first, visiting nodes and their outgoing references in symbol
order. A component is a single inductive with its generated support families,
a single postulate, or transparent definitions. In a definition component,
those whose types mention no head of that component are companions; the
others are members. If that leaves no members, all go in members instead.
The reader checks admissibility in file order, not by recomputing the
writer's component traversal.

#### Canonical declaration payloads

The blobs hold §3.2's canonical declaration encoding unchanged. Every
payload begins with its kind tag and symbol. An `opaque` then carries the
postulate label string. Next for every kind comes `level_params` and a list
of level variable numbers. Variable numbers for levels must fit unsigned
32 bits, including level variable occurrences. The remaining fields are:

| Kind | Remaining fields |
|---|---|
| `transparent` | Type, then body. |
| `opaque` | Type. |
| `inductive` | Parameter term list, index term list, level, former type, tag `constructors`, then the constructor list in family order. Each entry is `constructor`, symbol, argument term list, target-index term list, constructor type, `recursive_positions`, and a list of numeric positions. |
| `primitive` (prelude digest input only) | Type, then `opaque_type`, `literal` with the kind string and value blob that §3.2 requires, or `op` followed by its registry string. |

The core term grammar uses prefix tags. In this table, terms and levels are
encoded inline, while lists carry counts. The field labels indicate order,
not additional encoded strings.

| Term tags | Fields |
|---|---|
| `type`, `omega` | Level. |
| `var` | De Bruijn index. |
| `int_lit` | Blob of signed integer octets. |
| `const`, `ind_former`, `constructor_ref` | Symbol, level argument list. |
| `elim` | Family symbol, level argument list, parameter list, motive, method list, index list, scrutinee. |
| `pi`, `lam`, `app`, `sigma`, `pair`, `ascript`, `absurd` | Two terms in core order: domain/body for `pi` and `lam`, function/argument for `app`, first/second for `sigma` and `pair`, term/type for `ascript`, motive/proof for `absurd`. |
| `proj1`, `proj2`, `refl`, `quot_class`, `trunc`, `trunc_proj` | One term. |
| `let`, `eq`, `j`, `quot` | Three terms in core order: type/value/body, type/left/right, motive/method/evidence, and carrier/relation/equivalence, respectively. |
| `cast`, `quot_elim` | Four terms: source type/target type/evidence/value for `cast`; motive/method/respect/scrutinee for `quot_elim`. |

An encoded level is `level_zero`, `level_suc` followed by its level,
`level_max` followed by its two levels, or `level_var` followed by its
number. Canonical encoding uses kernel level normalization. At a join,
flatten the normalized operands into atoms `suc^n a` with `a` zero or a
variable; distribute any successors in those operands over their joins.
Deduplicate and keep the greatest offset for each base; a variable at
an equal or greater offset also absorbs a zero atom. Sort the surviving
pairs by offset, then zero before variables, with variables in numeric
order. Rebuild with successive binary maxima, associating to the left.
Outside a join, a successor retains its normalized operand. The reader
checks the unnormalized wire shape and compares reconstructed bytes later.
Signed integer octets use the shortest nonempty big-endian two's-complement
form, with `00` for zero.

#### Literal payloads

A literal's symbol is in `prim` with three components: `literal`, the
printed type symbol (namespace followed by `:`, then components joined by
`::`), and the lowercase two-digit-per-octet hex of the value blob. No
literal symbol is stored in its entry. Equal type and value octets give
one literal identity, including floating-point bit patterns.

The type must resolve among the admitted prelude names to the reader's
own checked carrier identity. The kind and canonical value bytes are:

| Kind | Carrier and value bytes |
|---|---|
| `string` | `String`; valid UTF-8 already in NFC. |
| `bytes` | `Bytes`; arbitrary octets. |
| `float`, `float32` | `Float` and `Float32` respectively; exactly eight and four big-endian bit-pattern octets. |
| `decimal` | `Decimal` or its checked pair carrier; four signed big-endian exponent octets, then the signed coefficient octets. |
| `integer` | A prelude fixed-width integer literal carrier other than `UInt8`; signed integer octets as above, within that carrier's range. The supplied fixed-width carriers here are `Int8`, `Int16`, `Int32`, `Int64`, `UInt16`, `UInt32`, and `UInt64`. |

No other carrier or kind is admitted. In particular, `Int`, `Char` and
`UInt8` values appear in terms, not as additional literal carriers.

#### Admission and refusal order

The reader uses its own bare prelude and registrations. A library reader
also receives the already checked identities it can reuse under 49 §6.
It works on a copy; refusal does not change the caller's environment.
The Rust reader requires a 256 MiB thread stack. The wire depth limit is
512 nodes on any term path, counting a leaf as one, and separately 512
on any level path starting at
its own root. It bounds the encoded shape, not kernel computation or the
size of reductions. The writer also checks this structural limit.

1. **Header.** An incomplete or malformed kind or version is `Structure`.
   A decoded wrong kind is `Kind`; a different decoded version under the
   known kind is `Version`. These checks precede the digest.
2. **Digest.** Compare SHA-256 of all supplied octets to the expected value;
   mismatch is `Digest`, before parsing the body.
3. **Structure.** Decode all sections and payloads without resolving their
   references. Refuse bad tags, UTF-8, section or constructor names, duplicate
   or out-of-order entries where prohibited, malformed lengths, excess depth,
   and trailing octets in a declaration or the file with `Structure`. Lengths
   must fit the reader's index size; a blob cannot extend past its input,
   and a list count cannot exceed the remaining octets at that point.
4. **Prelude.** Construct the reader's name table. A declaration outside its
   pre-source snapshot is `NotAPrelude`. Each listed prelude declaration must
   exist and match its canonical digest, or the result is `Prelude`. Make
   only those listed names and their constructor names available for decoding.
   Failure to obtain or encode the required stable names is `Names`.
5. **Literals.** Decode each value, check exact carrier and kind, and require
   canonical value octets; otherwise return `Literal`. Reuse an identical
   literal already available from the prelude or an earlier imported
   library when present. Otherwise admit a checked string or literal
   declaration at the verified carrier. A kernel refusal here is `Kernel`.
   Do not install a primitive registration from the file.
6. **Groups.** In file order, resolve references against the admitted names
   and the current staging described below. `const` can name a value
   declaration (including a literal), `ind_former` and `elim` require an
   inductive family, and `constructor_ref` requires a constructor. A missing
   name or wrong reference role is `UnknownName`. Check raw well-formedness
   of every input term to admission (`18 §4.2`), with `Scope` on failure.
   Types and definition bodies use the empty context. Parameters extend
   their telescope; indices extend a copy of the parameter telescope.
   Constructor arguments extend the parameters, not the family indices;
   targets use the completed argument context. Kernel refusal is `Kernel`.
   A group with a reserved library name must reuse the earlier library's
   checked group as specified in 49 §6; never admit it as a fresh group.
7. **Comparison.** Encode each admitted or reused source declaration at
   its saved name and require byte equality with its payload, or return
   `Compare`. This checks derived fields, including former and constructor
   types, recursive positions, normalized levels, and generated support
   declarations.
   Encode a reused declaration with the names that 49 §6 gives. It is not
   a comparison of a newly written whole file to the original.
8. **Reach.** Resolve the root (`UnknownName` if absent). Traverse checked
   types and transparent bodies, counting a constructor under its parent
   and a generated support family under its host. For an inductive head,
   traverse former and constructor types of both host and supports. Include
   the generated support declarations of reached heads and all reached
   literals in the final set. Compare it with the listed declarations and
   literals (constructor names are not separate entries in that set).
   A missing or unused entry is `Reach`; the error distinguishes whether
   the discrepant symbol was listed.
9. **Report.** Return the checked environment, root, admitted symbol bindings
   (including constructors), literal values, and the assumptions reached
   from the root. The report intersects the reached heads with the kernel's
   `trusted_base()` and sorts by symbol. An entry gives its kind, postulate
   label or primitive operation name where applicable, and its actual type,
   also available as canonical statement bytes. It does not treat an assumed
   type as a checked proof of that type.

For a data group the host family name can resolve to its own former during
admission. The kernel builds its constructors and support families. The
reader binds the saved constructor names to the resulting constructors in
family order, and each support to the generated family at its supplied
parameter position and sort. Constructor count, support count, and missing
support lookup mismatches give `Compare` at this stage. For a definition
group, decode and stage companion types first, then member types; names
within a list are not introduced until its types have been decoded and
staged. Then decode member bodies, then companion bodies, against both
staged lists, and admit them together. A postulate is admitted at its
checked type with the recorded label.

An open obligation that was represented by a reachable opaque declaration
comes back as an ordinary postulate assumption, with its statement. The
file has no obligation-status field; the reader neither reports it as open
nor records that it has been discharged. Consumers must not infer a
`proved` verdict from successful re-admission.

## 2. Relation to Existing Specs

NC1 reuses the existing contracts below and defines only the checked-core
compiler artifact that sits between them:

- `../30-surface/39-elaboration.md` defines how surface Ken becomes checked
  kernel core. NC1 records the result; it does not add a raw-source consume
  path.
- `../10-kernel/18-judgments.md` defines kernel admission, declaration kinds,
  and `trusted_base()` accounting. NC1 serializes the admitted declarations and
  their trust view; it does not add kernel authority.
- `../20-verification/25-protocol.md` defines obligation status and
  `trusted_base_delta` reporting. NC1 carries stable obligation/trust entries
  so the compiler package remains honest about assumptions.
- `../60-security/63-supply-chain.md` defines package/provenance roles and the
  "consume = re-check" posture. NC1 participates in that package world instead
  of redefining signing, policy, or provenance governance.
- `../70-behavioral/71-assumption-boundary.md` defines behavioral projection,
  status-to-field mapping, content-hash discipline, and the no-promotion gate.
  NC1 carries the relevant export reference/hash; it does not duplicate the
  `Q`/`P`/`Sigma`/`T`/`G` schema.

## 3. Header and Identities

A v0 package has a required header. A consumer must validate the header before
loading declarations, building dependency closures, or starting erasure.

- `package_kind` is the semantic value `CheckedCorePackage`.
- `version` is the integer `0`.
- `producer` identifies the emitting toolchain and checked-core package
  emitter.
- `kernel_ref`, `spec_ref`, and `primitive_registry_ref` identify the kernel
  contract, spec contract, and primitive registry that the checked declarations
  were admitted against.
- `package_identity` identifies the package/module set independently of source
  spelling.
- `dependency_semantic_hashes` lists every imported checked-core dependency by
  semantic hash.
- `source_identity` and source content hashes are provenance and diagnostic
  data only.
- `core_semantic_hash` and `artifact_hash` are distinct identities, defined
  below.

Unsupported `package_kind`, unsupported `version`, missing version, or a
malformed header is a loud reject before semantic use. There is no downgrade,
best-effort reader mode, inferred translation, or raw-source fallback.

### 3.1 Profile 1 Fingerprint Types and Hash Boundary

Profile 1 fixes the type of each fingerprint slot by `(package_kind, version)`
and the slot's role. There is no per-value algorithm identifier or algorithm
dispatch. Each computed fingerprint below is an unsigned 64-bit FNV-1a value
with offset basis `0xcbf29ce484222325` and prime `0x100000001b3`.

| Slot | Algorithm | Canonical preimage domain | Boundary |
|---|---|---|---|
| `core_semantic_hash` | FNV-1a 64 | `CheckedCorePackage`, followed by `0` and the canonical semantic inputs | Checked declaration graph to dependency, erasure, and executable consumers |
| `artifact_hash` | FNV-1a 64 | `CheckedCorePackageEnvelope`, followed by the header, semantic fingerprint, and canonical `CheckedCoreArtifact` payload | Exact package to provenance, erasure, and executable consumers |

The domain tags are encoded strings, not bare prefixes. The canonical
encoding uses unsigned big-endian 64-bit lengths and counts, including byte
lengths for UTF-8 strings and byte strings. Stable maps and sets use stable
key order (§3.2). The artifact preimage excludes its own fingerprint; the
serialized package carries that fingerprint separately. Profile 1 preserves
the existing encoding, including the earlier v0 empty-plan encoding (§4).

The `dependency_semantic_hashes` values in profile 1 are opaque strings.
Compare them exactly; a prefix such as `sha256:` is not a parsed algorithm
identifier. The duplicated maps name one dependency closure. The header
copy exposes the edges for inspection; the semantic copy commits them in the
semantic fingerprint. Reject disagreement; neither copy corroborates the
other by independent evidence.

`core_semantic_hash` is the canonical hash of checked-core meaning. It includes
the package kind and version, stable symbols, checked declarations, semantic
metadata, obligations, assumptions, `trusted_base_delta`, unsupported semantic
entries, Ω erasure plans when present, and dependency semantic hashes.
It excludes raw source bytes, diagnostic-only source display data, and
non-semantic annotations.

`artifact_hash` fingerprints the package envelope, not just the checked
meaning. Profile 1 covers the header, the semantic fingerprint and payload,
source identity, and serialized annotations. External signatures or
attestations remain governed by `63`; a fingerprint is not an attestation.

The package emitter supplies both fingerprints. Consumers recompute each
against its own preimage: the semantic check catches a different declaration,
trust boundary, or dependency graph presented as the same checked meaning;
the artifact check catches different provenance or diagnostic data presented
as the same package. Do not merge the slots. These are consistency checks
between cooperating producers, not authentication against adversarial input.
A fingerprint match is not a proof, a signature, or a collision-resistance
claim. Before use, recheck the package and its bindings; for proof claims,
recheck the checked declarations through the kernel (`18`, `63`). Preserve
provenance and explicit unsupported or unavailable evidence. A package,
Ward result, test, or monitor cannot promote a claim to `proved` (`71`).

Two packages with the same checked core and semantic metadata but different
comments, spans, formatting, or source spelling have the same
`core_semantic_hash`. Changes to a checked term, stable-symbol binding,
semantic metadata entry, obligation, assumption, trust delta, unsupported
semantic entry, or dependency semantic hash change its canonical input.

### 3.2 Stable Symbols and Canonical Inputs

`GlobalId` is a producer-local index only. A package emitter may use it to find
the already-admitted kernel declaration while constructing a package, but no
exported identity, canonical reference, semantic hash input, dependency edge,
obligation id, assumption entry, or primitive reference may depend on the
numeric `GlobalId` allocation order.

Every serialized reference resolves through an artifact-level stable symbol
whose namespace identifies the semantic role:

- top-level declarations use a canonical package and module-qualified
  declaration symbol;
- constructors use the parent family stable symbol plus the constructor name;
- primitives use the primitive-registry symbol string, not the primitive
  declaration's local `GlobalId`;
- modules use package-qualified module path symbols for export bookkeeping
  only; module paths are not kernel primitives;
- metadata entries key by the stable symbol or stable obligation id they
  describe;
- obligations use their stable clause ids, such as `f.ensures.0`,
  `Monoid.law.assoc`, or `f.temporal.0`;
- assumptions and trust entries key by the stable symbol or stable obligation
  id they attach to, never by a raw postulate id alone.

Canonical checked-core encoding is over semantic value sets, not producer append
order. Kernel `Level` values encode from semilattice normal form. Kernel `Term`
values encode their binder and argument order structurally, but every global,
inductive former, constructor, eliminator family, or primitive reference inside
the term encodes through the stable-symbol layer. Declaration, metadata,
recursive-group, dependency, obligation, assumption, unsupported, and annotation
tables that are semantically sets or maps sort by their stable key before
hashing.

The declaration of a literal encodes its value: after the tag `literal`
come the kind string and the value blob of §1.3 (*Literal payloads*). The
type of the declaration precedes the tag, as for every primitive. A
literal whose type and value have no such form has no canonical encoding,
and the emitter refuses the package. `Int`, `Char` and `UInt8` values
stand in the terms.

`core_semantic_hash` is computed from the canonical semantic inputs only:
stable-symbol bindings, checked declarations, primitive references, inductive
metadata, class/instance metadata, recursion metadata, effects/foreign
metadata, obligations, assumptions, `trusted_base_delta`, Ω erasure plans,
unsupported semantic entries, behavioral export references/hashes, and
dependency semantic hashes.
Changing comments, spans, formatting, source spelling, producer-local
allocation order, or non-semantic annotations must not change the semantic
preimage. Changing a semantic or trust input changes that preimage or a
referenced dependency/export input. This specifies hash participation, not
collision freedom.

## 4. Required Sections

Every required section below must be present. An explicitly empty section means
"none"; an omitted section means "invalid package". The optional `annotations`
lane is defined in section 8 and is not a required section. A package may not
use an unsupported entry or annotation to stand in for a missing required
section.

| Section | Payload | Reject |
|---|---|---|
| `header` | kind, version, refs | bad kind/version |
| `symbols` | stable names | missing/duplicate/orphan |
| `declarations` | checked graph | missing or bad reference |
| `omega_erasure_plans` (W3) | kernel-classified plan per checked declaration body | missing plan at erasure or malformed node ids/tags |
| `primitive_refs` | primitive metadata | primitive use gap |
| `inductives` | family/constructor metadata | inductive use gap |
| `classes_instances` | lookup/dictionary metadata | lookup metadata gap |
| `recursion` | groups, SCT, SCCs | recursive metadata gap |
| `effects_foreign` | rows, caps, FFI | effect/foreign gap |
| `obligations` | ids, goals, status | obligation gap/mismatch |
| `assumptions_trust` | assumes and trust delta | reachable trust omission |
| `behavioral_export` | `71` reference/hash | temporal/export gap |
| `hashes_provenance` | semantic/artifact hashes | hash mismatch |
| `unsupported` | explicit unsupported entries | malformed/reachable block |

**Deferred — W3 (`LANG-REFINEMENT-PROOF-ERASURE`).** The
`omega_erasure_plans` section is not an assertion that NC4 already emits
it. At W3, the section is a required semantic input to erasure, with one
plan per checked declaration body in the package; a missing plan on the
selected closure refuses before lowering. Earlier v0 packages may still be
validated and inspected without this section but cannot silently lower
through Ω-keyed erasure. The plan is keyed by the declaration's stable
symbol, never by a producer-local `GlobalId`.

For each checked body the plan holds three sets of **preorder node indices**
in that body's canonical encoding: `erased_subterms` names maximal subterms
whose inferred type has sort weak-head-normalizing to Ω; `erased_binders`
names λ or `let` binders whose domain is classified Ω; `collapsed_sigmas`
names `Pair` or `Proj1` nodes at a Σ whose codomain is classified Ω under
its carrier binder. In the package that a native build makes of its
normalized bodies, the first two sets may also hold the unread function
fields of `47 §1`. The emitter computes these in the typed context by
kernel inference and weak-head normalization, descending under binders;
it does not classify from serialized type spelling or a partial byte reader.
The structural validator rejects out-of-range node ids and an
`erased_binders` id not on λ/`let` or a `collapsed_sigmas` id not on
`Pair`/`Proj1`. The plan participates in `core_semantic_hash` and never
confers proof authority: a wrong plan can miscompile but cannot certify a
Ken proof. Runtime consumers fail closed when a selected declaration lacks
its plan (`47 §1`/§4).

Reject a missing or unknown kind or major version before semantic use.
Under a known profile, ignore or preserve unknown metadata keys inside
`annotations` as specified in §8. Reject unknown fields outside that lane
and unknown required features. A consumer does not guess the meaning of
an unknown field or honor a producer flag that marks it ignorable.

## 5. Declaration and Metadata Coverage

The symbol table is the semantic name surface of the package. Every top-level
declaration, constructor, class, instance, and obligation has exactly one stable
symbol. Every semantic reference inside a package resolves through a stable
symbol or a canonical reference defined from stable symbols. A local `GlobalId`
may travel as producer-side evidence for re-checking, but it is not the durable
identity across packages.

The declaration graph is total and closed:

- every declaration listed in `declarations` has a stable symbol;
- every metadata entry targets an existing stable symbol;
- every semantic use of a primitive, inductive, class, instance, recursive
  group, effect, foreign boundary, obligation, or trust entry has matching
  metadata;
- every dependency edge names an earlier declaration in the package or an
  imported package by semantic hash and stable symbol;
- every executable imported declaration reference maps the imported stable
  symbol to a dependency symbol whose semantic hash is present in
  `dependency_semantic_hashes`;
- a metadata entry for an absent symbol is invalid, even if the metadata is
  otherwise well-formed.

Declaration kinds follow the kernel API surface in `18`:

- A transparent definition records level parameters, checked type, checked
  body, dependency set, and source-span reference as provenance only.
- An opaque declaration records level parameters, checked type, opacity reason,
  and whether it contributes to the reachable trust delta.
- A primitive records level parameters, checked type, primitive reduction class,
  primitive symbol, partiality face, and primitive-registry reference.
- An inductive records family metadata, generated former type, constructor
  symbols, constructor argument telescopes, target indices, generated
  constructor types, recursive positions, and eliminator/admission status.
- A recursive group records the group id, member symbols, checked types and
  bodies, SCT/admission status, dependency/SCC relation, and whether the group
  is lowerable by the current compiler stage.

Class and instance metadata is required because dictionary lookup and lowering
must be surface-independent. A class entry records `Property` versus
`Structure`, parameter kind, field names/types/order, field purity/effect
metadata, class record symbol, and module/orphan-relevant data. An instance
entry records the dictionary symbol, canonical `(class, head)` key, field
effect rows, module/coherence data, and dependencies. The dictionary value is
still ordinary checked core; the metadata makes lookup and later lowering
reproducible without the surface declaration.

Effects, capabilities, and foreign declarations are coverage metadata in NC1.
Their enforcement semantics stay in `../30-surface/36-effects.md`,
`../60-security/61-information-flow.md`, `../60-security/62-authority.md`, and
`../30-surface/38-ffi-io.md`. NC1 requires declared and inferred rows, row
variables, performed effects, capability parameters/authority references,
boundary labels, foreign binding/marshalling facts, runtime-check obligations,
and declassify/audit references to be represented whenever they affect the
checked declaration graph.

### 5.1 NC3 Compiler-Metadata Coverage

NC3 makes the compiler-relevant coverage set explicit so native lowering never
has to recover checked meaning from raw source, naming convention, append order,
or absence. The metadata below is still checked-core package metadata. It does
not define native layout, runtime IR, ABI, backend lowering, Cranelift rules, or
compiler verification.

Every entry that affects runtime meaning participates in
`core_semantic_hash`. Non-semantic annotations may aid diagnostics, but a
consumer must not use them to decide whether a declaration is lowerable or what
runtime construct it denotes.

Required coverage areas:

- **Primitive registry entries.** Record primitive-registry symbol, checked
  type, reduction class (`opaque-type`, `literal`, or operation), partiality
  face, assumptions or obligations needed by that primitive, and lowerability
  status.
- **Data and constructors.** Record family parameters, indices, constructor
  symbols, argument telescopes, target indices, recursive positions, generated
  types, eliminator/admission status, and lowerability status for the family
  and each constructor.
- **Records and Sigma.** Record field names, field order, checked field types,
  runtime-field versus erasable law/proof-field status, projection metadata,
  and lowerability status. This distinguishes runtime data from evidence
  without committing to a native layout.
- **Classes, instances, and dictionaries.** Record class kind, parameter kind,
  canonical instance key, dictionary symbol, field order, field types, field
  effect rows, explicitly runtime fields, law/proof fields, coherence/orphan
  data, dependencies, and lowerability status. Dictionary values remain
  ordinary checked core.
- **Recursion.** Record recursive-group id, member symbols, SCC relation,
  structural or size-change admission result, checked bodies/types, diagnostics
  needed to explain rejection, and lowerability status.
- **Effects, capabilities, and foreigns.** Record declared and inferred rows,
  row variables, performed effects, capability parameters, authority
  references, boundary labels, foreign binding symbol, marshalling facts,
  runtime-check obligations, declassify/audit references, and lowerability
  status.
- **Obligations.** Record stable obligation id, goal-core reference, status,
  origin declaration, delegated export reference when present, and whether the
  obligation affects runtime meaning.
- **Assumptions and trust delta.** Record explicit assumes, holes, foreign
  postulates, declassify authorities, primitive assumptions, reachable
  `trusted_base_delta` entries, and whether each entry affects runtime meaning.

The emitter records the field names and their order in a
`CheckedFieldNamesV1` entry in `semantic.metadata`, using the metadata key
and encoding conventions of `CheckedRuntimeSymbolsV1`. The entry has one
row per admitted record or class: its stable symbol, the kind `record` or
`class`, and its field names in field order. The field types are already in
the declaration's checked payload and are not repeated here. Sort the rows
by the octets of their stable symbols, not by local declaration order.
This entry participates in `core_semantic_hash`. Omit it when there are no
records or classes; this change leaves the hash of such a package unchanged.
The entry does not populate the record/Sigma or class/instance lowering
metadata and does not change saved modules or version-0 saved exports.

Lowerability status is explicit and semantic:

- `supported` means the checked metadata is sufficient for the selected
  compiler stage to continue.
- `unsupported` means the package is valid checked core, but target lowering of
  any closure reaching the entry must fail loudly before erasure/runtime IR.
- `deferred` means a named later stage owns the decision; a consumer that is not
  that stage must treat the entry as not lowerable for its target.
- `requires-feature` means the entry lowers only when a named, versioned
  compiler feature is enabled; otherwise it fails like `unsupported`.
- `explicit:<state>` is reserved for versioned, named states with specified
  fail/continue behavior. Unknown explicit states reject for the current
  consumer rather than defaulting to support.

Omitting required metadata that affects runtime meaning is invalid package
data, not `deferred`. An unsupported or deferred entry is honest only when the
checked meaning is otherwise fully represented and the entry names the stable
symbol, section or field, reason, responsible later stage if any, and whether
it blocks target lowering.

## 6. Assumptions, Obligations, and Trust

NC1 packages must preserve the assumption boundary explicitly. For every target
closure the package exposes, `trusted_base_delta` is the reachable subset of
kernel `trusted_base()` plus explicit assumes, foreign postulates,
declassify-authority assumptions, and primitive assumptions that the closure
uses. The delta being non-empty does not make a package invalid by itself; `63`
and policy decide acceptability. Omitting a reachable assumption is invalid.

Obligations carry stable ids, checked goal-core references, status, originating
declaration, and provenance. A temporal delegated obligation carries the
delegation reference that projects through `71`; it is never promoted to a Ken
proof by being present in the package or by a later discharge attestation.

The package may include behavioral-export identity and hashes, but the
projection and no-promotion rules are those of `71`. The NC1 invariant is only
linkage: if checked-core metadata mentions behavioral or temporal obligations,
the package has enough stable references and hashes for a consumer to locate the
corresponding export, and none of those references can alter checked-core
meaning outside `core_semantic_hash`.

## 7. Compatibility

The compatibility rule is: preserve, bump, or translate explicitly.

**Preserve v0** when all v0 consumers assign the same checked-core meaning to
the same semantic payload. Surface syntax changes, elaborator refactors,
canonical field reordering, producer-local `GlobalId` allocation changes, or
new non-semantic annotations may preserve v0 if every required v0 field keeps
the same value set and interpretation.

A literal's value was not in the earlier v0 encoding: its payload ended
at the tag `literal`. That encoding remains valid for inspection, with
the fingerprints it carries, because the fingerprint is computed over
the stored payload and the shorter payload cannot be read as the longer
one. It does not state the value, so an equal `core_semantic_hash` of two
such packages does not show that their literals are equal. An emitter
writes only the longer form.

Version 0 also covers earlier packages without `CheckedFieldNamesV1`.
Their stored fingerprints can be checked, but the packages without that
entry do not state the field names of their records and classes. Equal
`core_semantic_hash` values for such packages do not establish equality of
field names or their order.

**Bump** the major version or use a new kind when the fingerprint type
changes or an annotation would acquire semantic force. Also bump when a
required semantic field is added or removed, `empty`/missing
semantics change, a default or value set changes, stable-symbol identity
changes, hash participation changes, a core term/declaration encoding changes
meaning, trust/obligation projection changes, unsupported/lowerability
semantics change, or a consumer would otherwise need to consult raw source to
recover meaning.

**Translate explicitly** only through a named translator. The translator names
source and target versions, maps every required field, recomputes semantic and
artifact hashes, preserves or conservatively widens assumption/trust data, and
fails loudly if any field cannot be translated. Translation produces a new
artifact identity and is never implicit at a consume boundary. A consumer
of a later profile N rejects an older profile M unless a named translation
from M to N is explicitly selected. Profile 1 is the first profile. The
same numeric fingerprint under another algorithm does not authorize reuse:
changing the algorithm changes the profile, which must be validated before
any comparison. Archived packages retain their original profile and can
be checked with its verifier without reinterpreting their fingerprints.

## 8. Unsupported and Extension Semantics

There are three separate cases:

1. **Invalid package data.** Unsupported package kind/version, missing required
   section, malformed required value, hash mismatch, unknown semantic field, or
   omitted reachable trust metadata rejects the package before semantic use.
2. **Explicit unsupported semantic entry.** A valid package may say a stable
   symbol or feature is checked but not lowerable by the current compiler stage.
   The entry names the symbol, field or section, status (`supported`,
   `unsupported`, `deferred`, `requires-feature`, or a versioned
   `explicit:<state>`), reason, responsible later stage, and whether it blocks
   package validation or only target lowering. Compiling a target whose
   dependency closure reaches a lowering-blocking entry rejects before
   erasure/runtime IR, naming the stable symbol and reason. No consumer may
   reinterpret an absent entry as `supported`.
3. **Optional metadata.** `annotations` is an optional map from namespaced
   strings to byte strings for diagnostics, display, profiling notes, or
   provenance decoration. Its keys are not required features. A consumer may
   preserve unknown entries or ignore their values for interpretation; it
   still includes the supplied map when recomputing `artifact_hash`. A
   missing map means an empty map and uses profile 1's empty-map encoding.
   No annotation affects checked meaning, dependency resolution, authority,
   obligations, trust, lowerability, or status. Adding a key cannot change a
   consume verdict for an otherwise valid envelope with recomputed artifact
   identity. A key that would change such a verdict must instead be a semantic
   field of a new major profile.

A producer that cannot represent the checked meaning of a declaration in v0 must
not emit a v0 package for that declaration. The unsupported lane is for honest
compiler-stage lowerability gaps, not for hiding semantic omissions.

## 9. Examples

- `Bool` records zero parameters, zero indices, constructors `False` and
  `True`, zero recursive positions, supported eliminator metadata, and
  supported family/constructor lowerability.
- `Nat` records constructors `Zero` and `Succ`, with `Succ`'s recursive
  position explicit and structural-recursion metadata available to accepted
  recursive groups over `Nat`.
- `Option A` records one parameter, zero indices, constructors `None` and
  `Some`, constructor argument metadata, and supported eliminator/lowerability
  status.
- `List A` records one parameter, constructors `Nil` and `Cons`, the recursive
  tail position in `Cons`, and recursion metadata for accepted definitions such
  as append or map.
- `fn idNat (x : Nat) : Nat = x` becomes a transparent checked declaration with
  stable symbol, checked type, checked body, dependency set, and no need for the
  original surface text.
- `Option`, `List`, and an indexed `Vec`-style family demonstrate inductive
  metadata: parameters, indices, constructor target indices, generated
  constructor types, and recursive positions must be represented explicitly.
- `catalog/packages/Core/Logic/Transport.ken.md` is a zero-delta equality/J baseline:
  checked proof combinators such as `subst`, `cong`, `cast`, `sym`, and `trans`
  stress proof terms and equality references without new assumptions.
- `catalog/packages/Core/Classes/LawfulClasses.ken.md` demonstrates class and instance
  metadata. Inductive carriers such as `Bool` can carry zero-delta law proofs;
  primitive-carrier laws such as audited `Int` laws remain visible in the trust
  delta instead of being silently treated as proved.
- A class dictionary such as an `Eq Bool` dictionary records the class symbol,
  head key, dictionary symbol, runtime method fields, erasable law/proof fields,
  field order, dependencies, and supported dictionary lowerability.
- A primitive operation such as `nat_add` records the primitive-registry symbol,
  checked type, operation reduction class, total/partial face, any associated
  obligation or primitive assumption, and supported or explicit unsupported
  lowerability.
- `catalog/packages/Data/Collections/Derived.ken.md` demonstrates recursive groups,
  inductive metadata, proof-returning declarations, and proof terms such as
  `sort_bool` and `take_drop_decomposition`.
- An accepted recursive group records its group id, member symbols, checked
  bodies/types, SCC relation, structural or size-change admission, and
  lowerability status. A rejected or stage-deferred group remains explicit and
  fails loudly if a target closure reaches it.
- `catalog/packages/Core/Classes/LawfulFunctors.ken.md` demonstrates higher-kinded
  class parameters, parametric instance heads, dictionary symbols, and package
  dependency closure.
- `read_bytes`/`send` rows and a `foreign os_write ... visits [FS]` binding
  demonstrate effect rows, capability/foreign metadata, runtime-check
  obligations, and FFI entries in `trusted_base_delta`.
- A `temporal{}` declaration demonstrates delegated behavioral data: NC1
  records stable obligation references and export hashes, while `71` defines
  the behavioral schema and no-promotion rule.
- `catalog/packages/Capability/Parsing/Parsing.ken.md` can demonstrate source identity, spans, bytes,
  and parser-result data. Its source fields are provenance/diagnostic facts, not
  a raw-source consume path.

## 10. Non-Goals

NC1 does not specify surface parsing, surface elaboration algorithms, raw-source
compilation, erasure syntax, runtime IR syntax, Cranelift lowering, register or
stack layout, calling convention, final ABI, object format, optimization
correctness, compiler verification, or any new kernel admission gate.

NC1 also does not promise that every checked Ken package is lowerable by the
first v0 compiler. A package may be checked, inspectable, and honest while a
target closure still rejects because it reaches an explicit unsupported
lowering entry. Loud refusal is the required behavior; silent source fallback is
not allowed.

## 11. Conformance Hooks

The conformance corpus for this chapter should use real emitted positive
artifacts once the emitter exists, then mutate one dimension at a time:

- valid v0 accepts after required-section and re-check coverage;
- missing `package_kind`, missing `version`, or unsupported `version` rejects;
- required section omitted rejects, while an explicit empty section can accept;
- omitted `annotations` accepts and means no non-semantic annotations;
- extension pair: an unknown namespaced key inside `annotations` accepts
  with unchanged `core_semantic_hash` and a changed artifact preimage;
  the corresponding unknown obligation or trust field outside the lane
  rejects, even with refreshed envelope fingerprints. Accepting both is
  not conformance;
- dropped metadata, orphan metadata, or primitive/class/inductive/effect use
  without metadata rejects;
- changing primitive partiality, data constructor recursion positions,
  record/Sigma runtime-field status, class dictionary fields, accepted
  recursion admission, effect/foreign boundary metadata, or obligation/trust
  runtime-meaning flags changes `core_semantic_hash`;
- a target closure reaching an `unsupported`, `deferred`, unmet
  `requires-feature`, or unknown `explicit:<state>` lowerability entry rejects
  before erasure/runtime IR and names the stable symbol;
- a target closure reaching a missing lowerability entry rejects before
  erasure/runtime IR and names the stable symbol;
- reachable `trusted_base_delta` omission rejects;
- W3-deferred Ω-plan cases: a missing plan refuses erasure; out-of-range
  ids or binder/Σ tag mismatches reject; changing a plan changes
  `core_semantic_hash` (`§4`);
- semantic hash mismatch rejects;
- equal checked-core meaning with different source spelling keeps
  `core_semantic_hash`;
- any consumer path that requires raw source for meaning violates this chapter.
