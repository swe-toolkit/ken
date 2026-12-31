# Ken-to-Ken static library artifact contract

> Status: **DRAFT (SPEC-NATIVE-LIBRARY-DATA-VALUES); static profile v1.**
> This chapter specifies the extension from scalar imports to text and
> first-order data. The saved-export format in
> [46 §1.3](46-checked-core-package.md#13-saved-export-version-0) remains v0.

## 1. Boundary

A library build produces a Linux static archive and a semantic companion
with the bound saved exports. A consumer builds against the companion and
links that archive only after validating these inputs. It does not need the
provider's source or checked-core package. The bound saved exports supply
declarations and proof terms for kernel re-admission. The archive supplies
executable code for the exports of the first table (§2). The consumer
compiles used non-type exports of the second table from their re-admitted
bodies. Types in the second table have no code. Linking
neither checks a theorem nor makes a native realization equivalent to
its checked definition. A library build can itself consume compiled
libraries. Its companion pins those libraries; its archive does not
bundle their archives. The final build request supplies them explicitly.

This chapter is for Ken-to-Ken static linkage on the same bound Linux target
ABI. The adapter uses the platform calling convention internally; that does
not specify a public C ABI. Shared libraries, Rust wrappers, FFI, package
discovery, lockfiles, and cross-compilation are outside this profile.
The companion supplies effect information for imports (§§2.2, 2.3, 6);
it does not add host dispatch to the archive ABI (§5). This profile does
not admit exports that merely pass on names from the prelude.
The profile adds no kernel rule, checked-core field, or native heap layout.
It changes the numbers used to identify native constructors and fields, not
where a value stores them.

## 2. Companion profile and identities

`(companion_kind = KenNativeLibraryCompanion, version = 8)` selects the
static profile `ken-library-static-v1`. This chapter requires only that
version; a companion of version 0 through 7 is refused at §6 step 1. The
native-name scheme, value protocol, type-shape encoding, and version-0
saved export are unchanged. The companion is neither an extension of
`CheckedCorePackage` ([46](46-checked-core-package.md)) nor an `available`
native binding in [48](48-executable-artifact-contract.md). Chapter 48
profile 1 still admits only `unavailable` or `unsupported` in its
executable native binding.
None of this chapter's admission-bearing fields is an annotation on another
kind.

A companion supplies the following required fields:

| Field | Meaning |
|---|---|
| `companion_kind`, `version`, `producer`, `spec_ref`, `companion_hash` | Kind, major version, producer, specification reference, and fingerprint of this envelope excluding its own fingerprint slot |
| Provider binding | `package_identity`, `core_semantic_hash` and `artifact_hash` of the provider's package. They name the library. The package itself is not supplied and the consumer does not recompute them; `core_semantic_hash` enters the native names (§3). |
| `library_abi_profile_id` | Identity of the selected library calling convention and import profile |
| First export table | Exports linked from the library: stable symbol, admitted shape, derived native name, `saved_export_digest`, and fixity |
| Second export table | Exports compiled in the consuming program and exports that are types: stable symbol, `saved_export_digest`, and fixity; no shape or native name |
| Type table | Public names of reached data types, constructors, classes, and other type definitions, bound to their saved symbols (§2.3) |
| Field table | Ordered field names for reached records, including private records, keyed by saved symbol (§2.3) |
| Declaration table | Declaration metadata and library dependency pins, keyed by saved symbol and kind (§§2.2, 2.3) |
| `native_archive_digest` | Exact native archive identity, not an object-only, extracted-content, or executable identity |
| `runtime_support_abi_identity` | Identity covering activation services, `NativeIntV1` and its arena, boundary value forms and borrowed layouts, erasure, and native constructor and field numbering (§§3.2, 4, 5) |
| `target_abi_identity` | The bound target's 32-byte `TARGET_ABI_MANIFEST_HASH` value |
| `import_set` | The undefined-symbol allowlist of the bound library ABI profile |

Supply a version-0 saved-export file for each export in either table.
The entry's `saved_export_digest` binds that file, not just its root. The
consumer re-admits the bound file and audits the resulting assumption report.

Reject an unknown kind or major version, a malformed or missing required
field, and an unknown field outside `annotations`. Under a known profile,
`annotations` is an optional map from namespaced strings to byte strings.
Unknown keys do not affect identity of checked meaning, authority or
evidence status, and their values are not interpreted for admission. They
still participate in the pinned envelope digest (§2.2, §6). There is no
downgrade, inferred translation, or fallback to another digest algorithm.
A later profile must type its own slots; equality of digest bytes cannot
make an artifact under an unsupported profile admissible.

### 2.1 Computed digests

| Slot | Algorithm | Exact preimage | Binding |
|---|---|---|---|
| `saved_export_digest` | SHA-256 | Every octet of the saved-export file (46 §1.3) | From each export entry in either table to the complete file to re-admit |
| `native_archive_digest` | SHA-256 | All bytes of the archive file, unchanged | From the companion to the archive that the consumer will link |
| Type-shape digest | SHA-256 | Canonical admitted type and the reached declaration digests (§3.1) | From a `data:` type string to its representation and checked declarations |
| Field-table digest | SHA-256 | The entire encoded field table in §2.2, including its entry count | Binds the record field names and their order in every native name in the first export table |
| Native-name digest | SHA-256 | Canonical export-name preimage in §3 | From provider identity, export, ABI shape, and field-table digest to the native symbol |
| `companion_hash` | SHA-256 | Canonical companion fields below, excluding `companion_hash` | From the envelope to its provider, both export tables, ABI, and archive bindings |

Kind, version, and slot fix the algorithm. There is no per-value algorithm
identifier. The digest value has 32 bytes. Matching archive bytes relies on
collision resistance; matching the envelope digest is not a signature or
a substitute for provenance and policy checks under 63. These digests do
not certify the archive's behavior. The saved-export slot uses the reader's
existing digest rather than a package fingerprint or a root-only digest:
the reader gets the expected digest for the whole closure from the pinned
companion (§6).

### 2.2 Canonical companion fields

Write `u64be(x)` for the eight unsigned big-endian bytes of `x`, `blob(b)`
for `u64be` of the byte length followed by `b`, and `enc(s)` for `blob` of a
string's UTF-8 bytes. Use the chapter 46 canonical stable-symbol field
encoding where indicated: `enc("symbol")`, the encoded namespace string,
the component count as `u64be`, and each component as `enc` in order.
Use raw digest bytes, not hexadecimal, in digest fields.

For `companion_hash`, concatenate these fields in order:

1. `enc(companion_kind)`, `u64be(version)`, `enc(producer)`, `enc(spec_ref)`.
2. The provider `package_identity` in canonical stable-symbol encoding,
   then `u64be(core_semantic_hash)` and `u64be(artifact_hash)`. These are
   the provider's chapter 46 identities; no provider package bytes are
   carried or encoded here.
3. `enc(library_abi_profile_id)` and the first export table. Encode it as
   its `u64be` entry count followed by entries sorted by the byte order
   of their canonical stable-symbol encodings. Each entry contains that
   encoding, then the declared shape as an argument count and encoded type
   strings (the grammar of §3 steps 7–9), then `enc` of the recorded name,
   the 32 raw bytes of `saved_export_digest`, and the export's fixity: `enc`
   of `infixl`, `infixr` or `infix`, then `u64be` of its precedence, 0 to 9.
   The fixity is always given; without a declaration it is `infixl`, 9
   (32 §6). Another word or a larger precedence is an invalid field. A
   claimed shape can be encoded before its admission is decided at §6 step 4.
4. The second export table, directly after the first: `u64be` of the entry
   count, followed by entries in strictly ascending order of
   `canonical_symbol_bytes`, not the printed symbol. Each entry is the
   canonical stable-symbol encoding described above, the 32 raw bytes of
   `saved_export_digest`, and fixity encoded as in the first table. There
   is no shape or native name. An empty table still encodes its zero count.
5. The type table: `u64be` of the entry count, then the entries in
   ascending UTF-8 order of public name, and entries of one name in the byte
   order of their symbol encodings. Each entry is `enc(public name)`
   followed by the canonical saved symbol of the declaration it names
   under §2.3.
6. The field table, directly after the type table: `u64be` of the entry
   count, then entries in strictly ascending byte order of their canonical
   saved-symbol encodings. Each entry is that symbol encoding, `u64be` of
   the field count, then each field name as `enc` in field order. An empty
   table still encodes its zero entry count.
7. The declaration table, directly after the field table: `u64be` of the
   entry count, then entries in strictly ascending order of canonical saved
   symbol octets, breaking ties by the UTF-8 bytes of the kind. An entry is
   the canonical saved symbol, `enc(kind)`, then `blob(content)`.
8. The 32 raw bytes of `native_archive_digest`, then `enc` of the runtime
   support ABI identity string and the 32 raw bytes of `target_abi_identity`.
9. The `u64be` import count followed by each symbol name as `enc`, in
   ascending UTF-8 byte order.
10. The annotations count as `u64be` followed by entries in ascending UTF-8
    key byte order, each as `enc(key)` then `blob(value)`. A missing map
    uses the empty-map encoding. Values are not interpreted in validation,
    but their canonical bytes participate in the envelope digest.

A declaration entry has the key (saved symbol, kind). The recognized
kinds, in UTF-8 order for a given symbol, are `class`, `effects`,
`instance`, `library`, `module`, and `requires`.

The content of `class` is `u64be` of the field count, then for each field
in field order `enc` of its name, `u64be` of its mark (`0` for none, `1` for
`const`, `2` for `fn`, `3` for `proc`), and what a read of the field releases
(`33 §5.2`): `u64be(0)` followed by the row, encoded as item 1 of `effects`,
or `u64be(1)` if the field releases a label of its own. The consumer forms
that label from the class and the field. The count can be zero.

The content of `effects`, in order, is:

1. The declaration's own effect row: a `u64be` label count, then `enc` of
   each label in strictly ascending UTF-8 byte order.
2. The effect row the declaration carries as a type, encoded the same way.
3. The declaration's charged positions: `u64be(0)` for none stated (charge
   all positions), or `u64be(1)` followed by `u64be` of the position count
   and `u64be(0)` or `u64be(1)` for each position in order. Here `1` charges
   that argument's row and `0` does not.

The content of `instance`, in order, is:

1. `u64be` of the number of parameters of the instance head. They are the
   first arguments in the checked type of the instance; the arguments
   after them are its premises.
2. The head: `u64be(0)` if the checked type states it; `u64be(1)` followed
   by `enc` of the variable's name in the source if the whole head is one
   of the parameters; `u64be(2)` if the class has no parameter, so that
   the checked type states no head.
3. `u64be` of the field count, then the effect row of each field in the
   order of the class, encoded as item 1 of `effects`. A derived instance
   states an empty row for each field.

At §6 step 1 refuse another mark, release number or head number, a field
name that stands twice, labels out of order, and octets left over.

A `library` entry has a symbol in namespace `dep` with exactly one
component: the library's full dotted module path. Its content is the 32
raw octets of that library's `companion_hash`, with no inner length or
text encoding. The producer writes one entry for every library named by
its own build request, whether used by the source or not. This includes
any prerequisites that the producer's request had to supply under §6.
There is no entry when the request names no library. The producer refuses
an import library with the same module path as the library it is building.
At §6 step 1 refuse a `library` entry with any other content length or a
key that is not a module path in this symbol form, any other kind keyed
by a `dep` symbol, and a `library` entry for the companion's own module
path.

The content of `module` is `enc(path)`, where `path` is the full dotted
import path of the declaring file module (§2.3).

The content of `requires` is `u64be(parameters)` followed by
`u64be(premises)`. The former counts the arguments written at the call,
including any ordinary proof argument; the latter counts the proof
arguments inserted after them for source `requires` clauses. Zero premises is
invalid content. When there are no premises, omit the entry (§2.3).

Refuse an unknown kind, invalid encoding, or octets left over in a content
at §6 step 1. The producer refuses any row it must record that contains a
row variable. An `effects` entry is mandatory for each declaration in its
population in §2.3, even with two empty rows. Version 7 adds `class` and
`instance` without changing the other kinds. Version 8 adds to `class` what
a read of each field releases. Automatic instance exports under §2.3 add
entries, not a new form or version.

Each export symbol and each export public name occurs at most once across
both export tables. Duplicate keys or symbols in the other collections
are invalid, except that distinct declaration-table kinds can use the same
symbol and distinct public names can point to the same prelude symbol.
The type table is encoded in public-name order even before checking its
names and bindings at §6 step 4. Canonical ordering is not evidence
that a field's value is correct. Verify the supplied envelope fingerprint
and perform the independent checks in §6.

### 2.3 Consumer names

For the type and field tables and for declaration metadata, define the
**type reach** as follows. Start from every constant and
family in the declared checked types of the exports in both export tables,
before unfolding those types for shape admission. Include each export
that is itself a type as an additional root. Follow 46 §1.3's Reach rule
from those roots, not from the bodies of exports that are not types.
A reference inside an index can contribute a root. Producer and consumer
use the same reach rule. This does not change the reach from families in
the type-shape digest (§3.1).

The type table lists the reached non-prelude data types, constructors of
reached data types, and type definitions that the library module exposes
publicly (33 §§4.1, 4.3). A type definition is a transparent declaration
whose checked type ends in a sort after its parameters, including a
class. A type that carries an effect row is eligible on the same terms
as one that does not. A `pub data T` without
exported constructors contributes `T`; an exported constructor contributes
its own public name. The rule includes a reached parameterized type
definition and one naming a whole function type, such as `Op = Int → Int`
when an export is declared at `Op`. The definition and its parameters
come from the re-admitted declaration, not from a second description in
the companion.
A private type can still cross the boundary without a public name.
A library may give a public name to a reached type of another library
that it passes on. Bind that name to the taken checked identity (§6),
not to a second declaration.

For an export that is itself a type, the second export table binds a
saved export rooted at that type, including an inductive root where
applicable (46 §1.3). Its public name and any exported constructor names
are supplied by the type table under the same rules as for other reached
types. The consumer installs the type only through that table, not as a
second export binding; its constructors, record fields, and effects are
available under the ordinary rules for reached types. A class is
registered as a class with its named fields (§6 step 4).

An import from a library brings in the name of a `pub prop`, but not its
introductions. For an exported or passed-on proposition `Proof` in `P`,
the producer notes “a program that imports P cannot use Proof.intro”.
For a passed-on proposition, find the introduction under the declaring
module and tell the program to import that module to use it.

The type table also lists each public name the library module exposes
whose saved symbol belongs to the prelude, including types, constructors,
and functions. These names need not be reached or requested as exports.
They point to the consumer's own prelude declarations (§6 step 4). They
are not exports and have no saved-export files or native names of their
own. If the request names a passed-on prelude binding such as `readAt` in
`--library` together with an actual export, the producer accepts the
request and notes that every program already has the prelude binding.
A function passed on from another catalog module is still refused as an
export; the program imports it from that module.
A type passed on from another catalog module is not an export in the
second table; a program can import it from its declaring module. The
ordinary type-table rules still apply when such a type is reached.

The producer reports every public type name it leaves out, including an
unreached public data type or public class. It writes one line per omitted
name and the reason to standard error and returns the omitted names in
its build output. This does not fail the build or change standard output.
It does not report constructors separately or report unselected functions.

The field table lists each record in the type reach, whether public or
private, except a prelude record or one identified by another library's
reserved saved name (46 §1.3). It does not list a class: ordered class field
names, marks and released rows go in the `class` entry instead. For a
record taken from another library, use the field names supplied there.
For each entry, the consumer registers its ordered field names against
the re-admitted record identity, using the same owner name as a build
from source. A private record's fields remain accessible by
name on its values; the table does not publish a name for the type itself.
No layout or checked field type is supplied by this table; the field
types come from the re-admitted record body.

The declaration table has one `effects` entry for each export in either
export table and each declaration in the type reach above, except prelude
declarations and declarations identified by another library's reserved
saved name. This includes private declarations, whether or not they also
have a type- or field-table entry. A declaration that qualifies by both
routes still has one entry. Producer and consumer derive this same set
before checking the entries (§6 step 4).

The producer writes a `requires` entry for each declaration in the
`effects` population that has a source `requires`, including a type
definition with a premise. For an identity in that population, an
absent entry supplies no premise-insertion metadata and does not remove a
proof argument from the checked type. Effects and premise counts for a
declaration taken from another library come from that library alone.

The declaration table gives a `class` entry for every class contained in
its saved exports and an `instance` entry for every instance contained
in them, including declarations reached only in bodies and those not
public. Use the metadata of the originating library for an identity
taken from another library. An instance entry supplies the field rows
and the head facts that are not in the checked type; it does not make a
name importable. An instance's name is public exactly when its class is
public, even if its head is private. The name by which a program imports
an instance is made from its symbol: the last part of the class's full
name, `_instance_`, and the last part of the type's. If the type is no
declaration, it stands as the symbol has it.

A library does not export an instance of a class that is not public. A
public instance that needs one is exported, and a `where` does not find
it unless the library brings the other for another reason. Omit a
private-class instance from the export tables without a note, but retain
its `instance` entry if it occurs in the saved exports. There is no
visibility flag.

**Automatic instance exports (`LANG-NATIVE-LIBRARY-INSTANCES`).** If the
type reach holds the class or the head of an instance declared by the
library itself, add that instance to the second table with its own
rooted saved export, without requiring a request for that name. Apply
the visibility and admission rules above and in §4.1. For each added
instance, include its class, head and premises in the type reach; follow
their Reach closure. Repeat the selection and reach expansion until
nothing is added. This can bring an instance only because another
instance needs it. Do not add other instances of a file module just
because the library imports that module; those are available through
that module's import.

If a public instance eligible for automatic export cannot be exported,
for example because it rests on an unproved law, omit it and give the
reason. The note says that the program finds no such instance through
the library although it would from source. Give
the same consequence for an instance of a public class whose head
cannot be recovered because the class has no parameter (§6 step 4).

To determine the `module` population, take the union of:

1. The type reach above.
2. The Reach closure of each declaration of another library reached from
   the exports through checked types and bodies (46 §1.3).
3. Every instance of a file module in the saved exports and its Reach
   closure, including instances reached only through bodies.
4. Every assumption of a file module in the saved exports and the Reach
   closure of its statement.

Of this union, list the non-prelude declarations that a file module
declares and that are not identified by another library's reserved saved
name. Producer and consumer use the same rule. The path names the
declaring module, not a module that merely imports it. Generated support
families follow their host family's module. The rule applies also when
the library itself is built from a file module. An inline module is not
a file module; the shape of its saved symbol is not evidence of origin.
The additional reach in items 2–4 does not extend the field, `effects`,
or `requires` populations. In particular, a function reached only from
a body by these rules does not need an `effects` entry merely on that
account.

The consumer publishes the type table's names as for a source import,
subject to the restriction on proposition introductions above.
It registers each export's own and carried rows under both the imported
name and checked identity. For reached declarations it registers carried
rows and charged positions by checked identity, and also under any public
name it imports for them. A carried row matters even for a type the
consumer cannot name. Type and constructor names need no fixity.
Diagnostics use the source names of constructors by re-admitted identity,
even when a constructor is not exported. Those names do not introduce
import bindings or change stable symbols or the consumer's package
identity. Names pointing to the prelude keep its existing identity.

A declaration with a `module` entry can share an existing checked
identity from the program's corresponding file module or an earlier
library's `module` entry. Both declarations must have the same saved
symbols, including constructor symbols, the same canonical declaration
octets throughout their reached closure, and agreeing metadata where
applicable: record field names, effects, premise counts, class field
names, marks and released rows, and instance facts (§6 step 4). The consumer
checks these conditions in §6 steps 3 and 4. It uses the existing identity
without admitting a second declaration. If the consumer does not yet
have it, the first library to supply it admits it and makes it available
for later libraries. When a library passes on a reused type, its public
binding points to the existing global name; it does not introduce a new
canonical spelling or register the record or constructors again.

A catalog declaration reached only from an export's body is not shared
on that account alone; items 2–4 above can require it to be shared. A type
supplied by another library keeps that library's checked identity when
reused under §6. A library's own source types outside these reuse rules,
including its inline modules, remain distinct even if the program has a
type with the same spelling and content.

## 3. Export identity and native name

The export is the package- and module-qualified stable declaration symbol
from 46 §3.2, checked against the saved-export root at §6 step 3. The
native name is not an independent export name. Compute it from these
bytes in order:

1. `enc("KenNativeLibraryExportName")`.
2. `u64be(2)`, the name scheme version.
3. `enc(library_abi_profile_id)`.
4. The provider `package_identity` in chapter 46's canonical stable-symbol
   encoding (§2.2). The field is structured; do not encode its display
   spelling as a string.
5. `u64be(core_semantic_hash)` of the provider.
6. The export's stable symbol in chapter 46's canonical stable-symbol
   encoding (§2.2): `enc("symbol")`, the encoded namespace string, the
   component count as `u64be`, and each component as `enc` in order. Do
   not encode its display spelling.
7. `u64be(n)` for the number of arguments, with `n ≥ 1`.
8. `enc(t1)` through `enc(tn)` in parameter order.
9. `enc(r)` for the result type.
10. The 32 raw octets of the field-table digest (§2.1), with no length
    prefix. Use the digest of the whole table for every export.

Steps 7–9 use the type strings of §3.1; there is no separate shape string.
The symbol is the ASCII prefix `ken_lib_v1_` followed by 64 lowercase hex
digits of the SHA-256 digest of those bytes, for 75 bytes in total. The
consumer recomputes it. A different provider semantic fingerprint changes
the input to this derivation; neither a matching name nor linker resolution
replaces pre-link validation. The saved-export digest binds the file for
re-admission; it does not enter this native-name preimage.

Each library object defines the Global adapter for its export. That adapter
calls the export's checked target lowered within that object. The target
and any helper code lowered into that object stay Local, including
internal unit names whose ordinals have no semantic identity. The object defines no
other Global, no `main` or `ken_nc23_entrypoint`, and no initializer section.

### 3.1 Type strings

The eight named types in the first row of §4.1 use their exact names as
strings. A pair represented by its first part uses that part's string;
for example, `Char` uses `Int`. Every other admitted type uses `data:`
followed by 64 lowercase hex digits of SHA-256 over the following bytes:

1. `enc("KenLibraryTypeShape")`, `u64be(0)`.
2. The type encoding below. Use canonical saved symbols (46 §1.3).
3. `u64be` of the number of declarations reached from the families in
   step 2, following 46 §1.3's Reach rule from those families, not from the
   exported function body. In the symbol order of 46 §1.3, encode each
   reached declaration once as its saved symbol and the 32 raw octets of
   SHA-256 of its canonical declaration payload. Generated support families
   count as declarations. Literals do not: a payload that uses one names it
   by a symbol that holds its type and value.

| Type | Encoding in step 2 |
|---|---|
| Named type in the first row of §4.1 | `enc("prim")`, `enc(name)` |
| Pair not represented by its first part | `enc("pair")`, then each part in order as `enc("proof")` or `enc("value")` followed by the encoding of the part's type |
| Data family application | `enc("data")`, the family's saved symbol, its parameter count as `u64be`, then each parameter in order as `enc("type")` followed by the encoding of its argument type, or `enc("value")` with no argument bytes |

For the recursive type encoding, replace a pair represented by its first
part with that part. The value parameters themselves and all indices are
omitted. The declaration payloads still bind constructor order, names,
and field types. A change of payload changes the input to the type
string, even if the type's printed name stays the same. At §6 step 4 the
consumer derives the strings from the re-admitted declarations. At step 6
they enter the native-name check.

### 3.2 Native constructor and field numbers

Every native object, whether for a library or for a program, uses the
following number rule. Take the first eight octets of SHA-256 of the
identity preimage, read them as an unsigned big-endian integer, and clear
the high bit. A build refuses a zero number or the same number for two
distinct identities in one object. The number is opaque: object code
stores or compares it, rather than using it as a local table position.

For a constructor, concatenate:

1. `enc("KenConstructorIdentity")`, `u64be(0)`.
2. For a prelude family, `enc("prelude")`. For a family declared by a
   file module, `enc("module")`, without a package identity. Otherwise,
   `enc("source")` followed by the declaring package's `package_identity`
   in canonical symbol encoding (§2.2).
3. The constructor's saved symbol in the canonical encoding of 46 §1.3.

An imported non-prelude family with a `module` entry uses the module
case. A reused family keeps the constructor identity of the supplying
library. In the source case this uses that library's `package_identity`
and constructor symbol in every object, including another library's
object. A `library:L` saved-export alias is not a new constructor
identity. Otherwise, an imported family in the source case uses the
provider's `package_identity` from the companion, not the consumer's
identity or local import spelling.

For a record field, concatenate `enc("KenFieldIdentity")`, `u64be(0)`, and
`enc(label)`. A pair uses `first` and `second` as its labels. The constructor
rule raises the runtime-support ABI's `LIBRARY_ABI_PROTOCOL` from 1 to 2.
The callable value forms of §4 and the heap layout are unchanged.

## 4. Callable shapes and carrier layout

### 4.1 Admitted types

An export of either table is public, closed, and declared in the library
source. For the first export table, it must be a function with at least
one argument and the checked shape described below. A stated row alone
does not change this shape or put host dispatch in the archive. It has no
type parameters or proof arguments, even if erasure would remove them.
An argument or result type may refer to an earlier argument only as an
index or value parameter of a data family, as in `Vec Int n`.
The admitted checked shape must also match the erased callable. Consumers
refuse any other shape in the first table at §6 step 4, in the unsupported
lane of 48 §9, not as unavailable evidence.

For the first export table, the checked body must take all arguments of its
type before computing, with a leading lambda for each argument. An otherwise
eligible function with fewer leading lambdas goes in the second table, and
consumers refuse it in the first table at §6 step 4.

Unfold the checked type one step at a time, using the first applicable
rule. In particular, test for a class before each unfolding step; do not
accept its unfolded representation as a pair. The named primitive and
prelude types below refer to checked identities, not to spellings.

| Type | Admission |
|---|---|
| `Int`, `Bool`, `String`, `Bytes`, `UInt8`, `UInt16`, `UInt32`, `UInt64` | Admitted. |
| A class, at any step of unfolding | Refused. |
| The prelude's `ExitCode` | Refused; one of its forms is only read at the end of a program. |
| A pair with a proof second part, including `Char` | Admitted as its first part if that part is admitted. |
| Any other pair | Admitted if each part is admitted or a proof and they are not both proofs. A pair reached by unfolding a name that is applied to arguments is refused in this profile. |
| A fully applied data family | Admitted if the family is admitted and each type argument is admitted. |
| No preceding rule applies after unfolding | Refused. This includes functions, types, propositions, `Float`, signed fixed widths, `Cap`, quotients, and stuck types. |

A family is admitted if each parameter is a type or a value, not a
function into types, and each constructor field is admitted or a proof,
taking the family's type parameters as admitted when checking its fields.
Check each family once, including families reached through recursive
fields. A field that would carry a function or a type as a runtime value
refuses the family.

An eligible export that is itself a type, or whose checked type or checked
body does not meet the first-table rules, has no native name. List it in the
second export table. Compile a used non-type export from its saved checked body;
for a type, only the checked declaration and its bindings are needed.
No value crosses by a call to a second-table export. The producer refuses
a requested export that has neither a transparent body nor an inductive
declaration (“it has no body”), or that has level parameters (“it is
polymorphic”). A class is a type export. A function over a class belongs
in the second table, not across the native call boundary. In particular,
`--library Shows` selects the public class `Shows` itself, not an instance
declaration with that class name, and does not give the diagnostic
“it is not declared `pub`” for the public class.

A saved export holds the checked type, not the distinction between
ordinary proof arguments and those supplied for `requires`. The
producer records the two counts from its precondition metadata (§2.2)
and checks them against the checked type by §6 step 4. A premise is a
proof argument, so an export with one goes in the second export table;
this adds no first-table callable shape.

Before writing the companion, the producer checks export rows by the
rule in §6 step 4. If a body reaches an effect not stated in its row, the
refusal names the export and effect and says that the body reaches the
effect although the row does not state it. The source-pure `big` passes
an `Acts Bool` dictionary to a function that reads only its pure `size`
field. The walk follows that field, not `go`, so `big` is admitted with
an empty row even when `go` uses `Console`. An export whose walk reaches
that effect through `go` must state it.

Subject to these checks, the second table admits data types and transparent
definitions whose checked type ends in a sort (including records and
parameterized types or propositions). It also admits constants, theorems,
ordinary or premise proof arguments, and arguments that are functions on
types or into propositions. Type-level arguments are erased as in a build
from source. An export may have an own row or a row inside its type; the
ordinary effect checks still apply, with the metadata restored as in §2.3.
For a non-type export in the second table, the producer gives the reason
it is not linked from the archive and notes that a program using it
compiles it. It does not give that compilation note for a type.

### 4.2 Erasure at the seam

Use the checked proof classification of 47 §1. A constructor proof field
keeps its slot, containing immediate `False`; neither side reads it. The
family's parameters and indices are not stored. A constructor field that
supplies an index is still an ordinary field. A pair with a proof second
part is represented by its first part. A pair with a proof first part is
a record with only the `second` field.

### 4.3 Carrier and value forms

The v1 adapter uses the bound target's platform C calling convention:

```text
(services: *GeneratedActivationServicesV1, args: *const [Carrier; n],
 result: *mut Carrier) -> u64 status
```

A `Carrier` is 16 bytes, aligned to 8, with native-endian `u64` words
`word0`, `word1` in that order. `args` points to `n` carriers at stride 16
and alignment 8, even with mixed parameter types. `result` points to one
carrier. The words are in-memory values, not a byte serialization.

- `Int` uses `NativeIntV1` in place: `word0` is the tag and `word1` the
  payload. Tag 0 holds an unboxed `i64`; tag 1 holds an index in the
  caller's native-Int arena reached via `services`.
- `Bool` uses `word0 = 0` or `1`, and `word1 = 0`. A different incoming
  Bool carrier traps; the adapter does not normalize it.
- `UInt8`, `UInt16`, `UInt32`, and `UInt64`, and restricted types over them,
  use `Int`'s carrier. A type represented by the first part of a pair uses
  that part's carrier.
- For every other admitted type, `word0` is the value's boundary word in
  the caller's activation and `word1` is zero. A nonzero `word1` traps.
- Status 0 means the adapter wrote the result. Any nonzero status is a
  trap and leaves the result unspecified.

Each side must read every form that units of one program can pass for
that checked type. This includes both `Nat` immediates and its node,
`Result` in host-result and node forms, and borrowed and copied forms for
lists, pairs, and `Bytes` from process input. A match traps on a tag or
number it does not recognize. An empty list is a node with `Nil`'s number
and no field. A value of a family with one constructor and no field is
likewise a node with that constructor's number and no field.

No closure, frame, or host-dispatch context crosses.

## 5. Runtime ownership and archive boundary

The consumer executable is the sole owner of the boundary store,
activation, services block, and process frame. Its generated stub creates
and destroys them and its link includes `libken_runtime_support.a` exactly
once. The library receives caller services, not a second runtime. A large
`Int` and other nodes created by the library belong to the caller's
activation. Nodes are immutable after construction, so a result can share
nodes with an argument; an adapter does not copy a value merely to cross
the boundary. A loop in the library frees only nodes made since that loop
began. Nothing outlives the activation. Its capacity is the caller's;
exceeding it traps as in 44 §2. No pointer into the library's own data
crosses. A library text constant is copied into a node in the activation.

Local helper copies share the arena only under the same runtime-support
ABI. The consumer matches both the runtime-support ABI identity and the
target ABI identity against its own. The new numbering rule raises the
runtime-support ABI's value protocol number even though the heap layout
is unchanged. Later changes to the meaning of values under §§3.2, 4, or 5
also require a different protocol number, even without a layout change.

The archive contains only the companion-bound library objects. They have
no mutable globals, initializers, or runtime-support members. Local
read-only data is allowed. The defined Global-symbol set must be exactly
the set of derived exports, with a unique definition for each. Undefined
symbols must be in the bound profile's import set or be admitted native
export names from the libraries listed by this companion. The `import_set`
field itself is still the set fixed by the supported ABI profile. For
`ken-library-static-v1` the set remains:
`free`, `ken_activation_v1_cstack_pop`, `ken_activation_v1_cstack_push`,
`ken_activation_v1_cstack_top`, `ken_activation_v1_loop_head`,
`ken_activation_v1_record_region_capacity`, `ken_text_v1_nfc`, `malloc`.
No host-dispatch import (including `ken_host_dispatch_v1`) or selected-call
import is admitted. A library `U` built with `L` does not contain the code
behind `L`'s native export names; it leaves such calls undefined for the
final link against `L`. Each export defined by `L`'s archive has one
definition in the program, regardless of how many libraries use it.
A call through `U` uses the same activation services. An export of `L`
without a native name is compiled from its checked body where it is used,
in `U` or the program, with the ordinary rules for Local code.

## 6. Consume before link

The same import checks apply to a program build and to the build of a
library from an isolated file or a catalog module. In a library build,
put the `--import-library` options before `--library`, for example
`ken native-build --import-library L.kenlib <hash> --library two U.ken out`.
An import option after `--library` is `C0028`: “--import-library stands
before --library”.

For each library the build request supplies the companion and the expected
`companion_hash`, obtained independently of the supplied files. It covers
every other field, including both export tables, the type, field, and
declaration tables, the archive digest, and the saved-export digests. A pin
of the provider's identity and meaning alone would admit a foreign archive
under a companion written for it.

A missing pin, companion, saved export, or archive, and any failed check
below, refuse before linking. They do not cause source fallback or local
recompilation of an export in the first table. Compiling an admitted
second-table export in the consuming program is not a fallback. Apply
the checks in this order. Run steps 1 and 2 for all supplied libraries
first to obtain their module paths and validate their pins. Each supplied
path identifies one library; two builds of one path cannot be supplied
as separate libraries. Check every supplied companion's `library`
entries against the request before loading any source. The request must
supply each listed library, pinned to the recorded `companion_hash`,
before its dependent. Do not look up or load an unrequested library.
Process the remaining steps in the order in which the request names the
libraries.

For a dependency entry in `U` naming `L` with hash `<a>`, check presence,
then hash, then order. The dependency refusals at step 2 are:

| Condition | Class | Diagnostic |
|---|---|---|
| `L` is absent | `Missing` (a library that it was built with is missing) | `U was built with the library L, companion_hash <a>; name it before U` |
| The supplied `L` has hash `<b>` instead of `<a>` | `Pin` | `U was built with the library L of companion_hash <a>; this build has the one of <b>` |
| The pinned `L` is named after `U` | `Order` | `name the library L before U` |

When building `U`, give one note per listed library:
`a program that uses U must name the library L before it`.

Before processing a library at step 3, load every not-yet-loaded file
module the program reaches through source imports, directly or
transitively, whose imports do not depend on a library still to be
processed. Use the ordinary isolated module scope. A module that cannot
be read is left to the ordinary load to report. If a later source load
would load a module for which an earlier library already supplied a
`module` entry, refuse rather than admit two copies. For example, if
`Some.X` imports library `T` and library `B` was already read, report:
“Some.X was built into the library B; name the library T, which Some.X
imports, before B”.

| Step | Check | Refusal class |
|---|---|---|
| 1 | Validate companion kind, version, required field encoding, and `companion_hash`; require version 8 and `ken-library-static-v1`. Check the second export table's order and uniqueness across both export tables, the field table's strict symbol order, and the declaration table's keys and content encodings (§2.2). Refuse unknown declaration kinds and trailing octets in entry content. | Invalid companion/profile |
| 2 | Compare each `companion_hash` to its request pin, then validate presence, pinned hash, and request order for every recorded library dependency | Companion mismatch or dependency `Missing`, `Pin`, or `Order` |
| 3 | Read every listed export in either table using 46 §1.3 and the digest from the companion, comparing shared declarations as below. Verify its root and audit the reader's assumption report: report assumptions of the consumer's own prelude or taken from file modules the program itself has loaded; refuse others | Saved-export, shared-declaration, root, or trust refusal |
| 4 | Verify each first-table export's shape from the re-admitted declaration (§4.1), recompute its type strings (§3.1) and compare them, check each second-table declaration as below, and validate the type, field, and declaration tables | Unsupported export shape, shape mismatch, or invalid type, field, or declaration table |
| 5 | Recompute SHA-256 over the exact archive bytes to be linked and compare to the companion | Archive digest mismatch |
| 6 | Check target and runtime-support ABI identities and the profile import set, recompute the derived export names, and validate the archive members and their Global and undefined symbol sets, allowing only the profile imports and admitted native names of listed libraries as undefined names | ABI, export binding, or symbol-set refusal |

A format check at step 1 can encode any well-formed declared shape; it
must not decide whether a type spelling or arity is admitted. That decision
belongs to step 4. Name derivation applies only to an admitted shape.

Both export tables encode fixity. The consumer gives each non-type export
the fixity of its entry, as an import from source does (33 §6). No step
recomputes it: a saved export holds checked terms and these have no fixity.
It is the provider's declaration, bound by `companion_hash` and the pin.

At step 3, the expected root of the saved export is the export entry's
`decl` symbol with its package component replaced by `source`. Check that
root after re-admission. The consumer uses the checked saved root and its
closure, not archive bytes or a decoded body view alone.

An assumption is taken from a file module for this check only when the
reader reuses the declaration's checked identity from a module the
program itself has loaded. Another assumption of the same spelling, or
one supplied only by an earlier library, does not qualify. Report each
admitted assumption as an assumption, not a proof. A refusal names the
assumption and, for a file-module assumption, the declaring module to
import. The rule applies even when the export reaches an assumption
only through a theorem, without reaching any instance.

For reuse at step 3, keep a separate checked name table for each earlier
library in the request. Include every name in its saved files that is
neither prelude-owned nor named as another library's declaration, even
when its identity was taken from a file module. Include declarations,
constructors and support families under the additional `library:`
component for that library (46 §1.3). Include their checked literal
bindings, without adding a component to literal symbols. One checked
file-module type may therefore have distinct names in different
libraries' tables. When reading literals, reuse identical literals from
these earlier imports rather than assign a fresh identity.

For a saved group named as belonging to library `L`, require `U`'s
companion to list `L` and the checked table for `L` to contain each group
member. Refuse a missing member or a member named as belonging to another
library. Use the table to take the existing group and its constructors
and compare as below; never admit a fresh copy of a library-named group.
A disagreement names the export, the differing declaration, and its
provider. For example: “two: the library was built with another plan
than the library L has”.

For file-module sharing at step 3, index the program's already loaded
file-module identities and the declarations supplied by earlier libraries through
`module` entries. Include their saved symbols, constructors, generated
support families, and referenced literals. For a group not yet known in
this library's reader that does not use reserved library names, reuse
it if each member has a `module` entry and an existing declaration from
the indicated module with the same saved symbol. Otherwise use the
normal group-admission rule. The existing rule for a group already known
to the reader still applies.

For a reused declaration, compare the file's canonical octets with the
existing declaration encoded as follows. The declaration itself and its
constructors have their checked names from the applicable module or
library table, not names supplied by the file: using the file's
constructor names by position could hide an exchange of two equally
shaped constructors. Every other reference has the name under which this
library's files have already bound its checked identity. That name can
differ from the one in the table: where `U` imports `Some.Kind` and calls
`L.make`, `U`'s files can call the family `source::Some::Kind::Kind` and
the table for `L` can call it `source::library:L::Some::Kind::Kind`. A
reference to an identity that this library's files have not bound is a
disagreement.
Compare referenced literals by their derived saved symbols, not by their
local identities. Check groups in dependency order so a differing
reached declaration is reported by its own name. Reuse does not bypass
the saved-export digest, closure, or assumption checks.

At step 4, register all listed classes provisionally by checked identity
before checking any `instance` entry or callable shape. Symbol order
need not put the class before its instances. Refuse a `class` entry on a
declaration outside the saved exports or without a transparent
chain of dependent pairs ending in the prelude's `RecordNil`, with at
most one parameter abstracted over the chain. Refuse a field count
different from the chain length, a repeated field name, or a symbol
that also has a field-table entry. Read the parameter kind, field types,
and the distinction between property and structure from the checked
declaration (33 §5); do not recover a source parameter name.

Refuse an `instance` entry on a declaration outside the saved exports
or unless:

- The checked type takes at least the stated number of arguments. Each
  argument after the stated parameters is a dictionary of a class the
  consumer knows, and the result is such a class applied to one head or
  to none.
- The number for the head fits: `2` exactly if the class has no
  parameter, `1` exactly if the head is one of the stated parameters
  itself, otherwise `0`.
- The field count is that of the class.

The first binders are the stated parameters even if one is itself a
class dictionary. Read the class, head when present, parameter kinds,
and premises from the checked type with that split. Checked terms do
not identify a class or instance as such, so they cannot reveal a
missing `class` or `instance` entry. The pin binds those facts, the class
field names, marks and released rows, and the producer's visibility decision.

For a head present in the checked type, lower the head out of the
premise binders by their number. Compute its key with the same
`instance_head_key` as source instance admission, in the context of
its parameters alone, including for a structural head. For tag `1`,
use the stated variable name for the key. Use the checked class
identity, not its spelling. Install in both the checked-key and
name-based instance maps as for a saved module; the instance's package
is the path of its declaring module, not a module that passes it on.
Give each library's own declarations a distinct module number for the
ordinary orphan check (33 §5.3); keep the ownership of reused identities.
An instance of head tag `2` is not installed in either map: the checked
type does not say which source head to use. It can still be compared and
reused as a file-module declaration and followed by the effect walk.
The program finds that instance for `where` by importing its source
module, not by asking the library to reconstruct a head.

If a distinct structure instance already has the same checked class
and head key, refuse at step 4, naming the class, head, and both
origins. This applies to two libraries and to a library and a source
module. Reuse of the same identity is not a second instance. For a
property class, keep the instance already selected for the key. The
program's own source cannot declare the second instance: it may declare
one only for a class or a head of its own (33 §5.3), and no library can
have an instance for that.

At step 4, require each second-table export to re-admit as a transparent
or inductive declaration with no level parameters. If it is not a type,
it must be transparent, and its checked type and checked body must not both
meet the first-table rules of §4.1. An export that meets them cannot move to
the second table. Failure is an unsupported export shape. Use the
registered class identities when checking both tables.

Also at step 4, each public name in the type table must occur once and
differ from every non-type export's public name. Each type export must
have a type-table entry binding its own public name to its own saved
symbol. Refuse a missing or different binding. A type-table symbol must
identify a checked non-prelude data type, constructor of a reached
data type, or transparent type definition reached under §2.3, or identify
one of the consumer's own prelude declarations under that declaration's
prelude symbol. Refuse a prelude symbol the consumer does not have or
whose declaration its prelude withholds from source. Otherwise bind the
public name to that existing prelude global. For non-prelude names the
producer determines interface visibility; the reader does not recover
it from the saved exports. Checking reachability does not
require the provider package.

Also at step 4, refuse a field-table entry whose symbol is outside the
record population of §2.3, or whose re-admitted declaration does not
have a transparent body that is a
chain of dependent pairs (Σ) ending in the prelude's `RecordNil`. Refuse
if the field count differs from the length of that chain or if a name
occurs twice in the entry. These checks do not recover the original names,
their order, or missing entries from checked terms.

Also at step 4, require exactly the `effects` keys of §2.3. Refuse both a
missing and an extra entry. Check the contents against the re-admitted
terms as follows:

- For an export other than an instance, the stated own row must contain
  every effect reached by its body. Check each listed instance's fields
  against their respective rows; for an instance export this replaces
  the own-row check. Start at the body or field being checked. Follow
  references to constants through their bodies, skipping types and
  proofs, including theorems. At a prelude declaration with an effect
  row, take the row from the consumer's own
  prelude and stop that branch. Merely constructing an operation as
  data is not a reached effect (36 §2.5). Keep the stated row; it may
  name more effects than the walk finds.
- For a family with stated charged positions, require one position per
  parameter and index, in telescope order. Require every position used
  in a checked constructor field type or constructor result index to be
  charged. Merely forwarding a parameter to the family in the constructor
  result is not such a use. This is a lower bound, not a reconstruction of
  the source mask: source may also charge a parameter because another
  parameter's or index's type refers to it. A declaration that is not a
  family must have none stated.

In the effect walk, take each longest chain `Proj2^k root` with or
without a `Proj1` around it, counting fields from zero. Look through
ascriptions and applied arguments to the head of `root`.

| Head of `root` | With `Proj1` | Without `Proj1` |
|---|---|---|
| A listed instance | Follow field `k` of that instance | Record that the instance is passed on from field `k` |
| Anything else | Record a read of place `k`, with the length of `root`'s chain if it has one | If `k ≥ 1`, record that a rest is passed on |

The length of a read comes from the checked type of `root` in its context.
Take its weak-head normal form. While that is a dependent pair type, count
one field and continue in the same way with its second component, under the
binder. If this ends at the prelude's `RecordNil` and the count is greater
than `k`, the count is the length `r`. In every other case, also when no
type is found, the read has no length.

Let an instance with `n` fields be passed on from field `f`. For each
recorded read of place `k` with length `r`, let `m = r − (n − f)`: so many
values stand in front of what is left of the instance. If `0 ≤ m ≤ k`,
follow field `f + k − m`; otherwise the read is not of that instance. For
each recorded read of place `k` without a length, follow every field from
`f` to `f + k` that the instance has. If a rest is passed on anywhere, follow
all that instance's fields from `f`.

This includes passing on the rest of an unknown dictionary, for example
`f (Proj2 d)`. Continue the walk and these implications until no new
visits, passed-on entries, or reads are added. Visit a constant body or
an instance field at most once per walk. Walk the root and all arguments
as in the ordinary walk; a listed dictionary is not thereby a visit to
all its fields. If the instance body is not a chain of pairs under its
lambdas, follow the whole body. The comparison uses lengths and not the
types of fields: a pure export can still be refused if it passes an
instance on and reads an unrelated record that is as long or longer.
This can refuse, but does not admit an unrecorded effect.

The producer uses the same validation before writing the companion. The
consumer cannot recover a type's carried row from checked terms. The
companion and pin bind it as they bind fixity. An effect stated only by a
type, including one carried to a call of an export by its argument type,
need not be found by the body walk. The trust report puts one line per
library under **Unavailable** (§7.3): “effects that its types carry: as the
companion states”.

Also at step 4, refuse a `requires` entry outside the `effects`
population. For each pair of counts, start at the declaration's checked
type in an empty local context. Traverse `parameters` binders and then
`premises` binders, without adding the two counts from the file. For each
binder, take the weak-head form of the current type in the current
context. If it is not a dependent function type, refuse: “its type takes
fewer arguments”. During the premise segment, require each domain to
classify in `Ω` using that context; refuse a non-proof domain, naming its
one-based argument position (“argument N is not a proof”), or a failed
classification. Extend the context with the domain and continue at the
codomain after each binder. An ordinary argument may itself be a proof.
The producer uses the same check before writing the companion.

This check does not reconstruct the original counts. Omitting a pair
causes no refusal at admission; supplying a different pair can pass if
all its designated domains are proofs. Such a pair can change the open
obligations or give `K0004`, but cannot remove a checked proof argument
or fill a value argument with a proof obligation.

Also at step 4, each `module` entry must name a declaration in the
`module` population of §2.3. The path's components must be a proper prefix
of the saved symbol's components after its package component, except for
a declaration with an `instance` entry and for one whose checked type is
a proposition. An instance is named after its class and an attached proof
after its subject (33 §8.2), and either can stand in another module.
Refuse any entry whose declaration the consumer already has from another
module than the one stated. Otherwise the pin binds the path. Every
non-prelude declaration reached from a declaration with a `module` entry
must also have a `module` entry or be taken from another listed library.
For a reused file-module identity, compare ordered record field names
and stated effects (own row, carried row, and charged positions) in the
populations that require those descriptions. Compare `class` and
`instance` metadata for reused declarations also when they were reached
only in bodies. A change to a proof field in an instance still fails
the checked declaration comparison at step 3. Declarations taken from
another library keep the metadata checked at that library's import.
Do not extend the populations for fields or effects on account of a
body-only reach.
When an earlier library supplied a declaration without describing it,
the missing description is unknown, not different: take and register
the incoming metadata. For example, a record supplied only through an
instance body can acquire field names when another library reaches it
in a type. An incoming omission of known record field names within the
field-table population does not agree. When both descriptions state
`requires` counts for the same identity, refuse differing counts. For a
declaration taken from a source module, use that module's premise
information.

A disagreement in the reused checked declaration at step 3, or in its
admission metadata at step 4, names the export and differing qualified
declaration and says where the existing declaration came from.
For example: “good: the library was built with another
Data.Sums.Validation.Validation than this program has”. If the existing
declaration came from library `A`, say “than the library A has” instead.

If a build with libraries reports `K0004`, add a line for each pair of
different declarations in the two types that share a last name. Give the
origin of each, for example: “Token of the library T and Token of this
program are two types”. Use “of the module Data.X” when the declaration
comes from that file module.

At step 6, use only the admitted first-table native names of listed
libraries as the additional allowed undefined symbols of §5. Reject
an undefined name from a library not listed by this companion, even if
that library appears in the final request. Derive the first table's
native names from the checked type strings and the whole field-table
digest. If the first table is nonempty, a
structurally valid field-table change, including an omitted entry, fails
the name check when the recorded names are unchanged. If the recorded
names are rederived but the archive is unchanged, it fails the archive's
Global symbol check. If there are no first-table exports, the archive
has no members and is still checked. In that case `companion_hash` and
the pin bind the field table, as they bind fixity; there is no native
name to cross-check it against.

Keep admission provisional until all checks and applicable provenance
and policy checks under 63 §3 succeed. The link uses the same archive
bytes checked at step 5. Install only the non-type exports as export
bindings; the type bindings come from the type table (§2.3). Install
admitted premise counts by checked declaration identity, not by import
spelling, preserving the premise information of declarations taken from
source modules as described above. At a call with the recorded number of
written arguments, use the same proof insertion as for a source
declaration: take each proof from scope or report its open obligation.
As in a build from source, an open obligation is reported and does not
itself refuse the build.

A source import of `L` also exposes the instance providers from the
modules `L` imports. A library import uses the listed instances instead.
Consequently, a `where` can give `NoInstance`, or `UnadmittedInstance`
if another import of the program brings the module, though it succeeds
from source; importing the instance's module in the module that has the
`where` supplies it. The reverse difference is also possible: `where`
can succeed with the library where source gives `UnadmittedInstance`
because the provider is not sole. In that case, the instance selected
with the library is the same one that source found before applying the
provider restriction.

Compile a used non-type second-table export from its re-admitted checked
body, preserving the declaration identities in its closure. A call from
that body to a first-table export still uses the linked adapter; the
program does not lower the first-table export's body. The same rules
apply to calls from a library's compiled code. In both cases a body
uses the instance named in its checked term; the consumer does not
perform a new instance search for that occurrence. Link each supplied
archive once, with the program and its runtime support; neither the order of the
archives at the linker nor a source import acts as a dependency pin.

## 7. Acceptance observations

### 7.1 AC-1: Separate compilation

Use a library L exporting `f : Int → Int` with meaning `f(x) = x + 1` and a
consumer C returning `f` of its input. Compare C built with only L's
archive, companion, and bound saved export (L's source absent) against the
single-graph build.
Both must return `42` for `41` and `9223372036854775809` for
`9223372036854775808`. The latter input and result exceed `i64`, exercising
the shared arena. These are required observations, not measurements.

In this separate-compilation case, C must return the value produced by
L's linked adapter for `f`, not an equivalent value computed locally.
Check that C's object has an undefined reference to `f`'s derived native
name and contains no lowered unit for `f`'s body, and that L's archive
member defines that name. These checks alone do not show that C uses the
adapter's result.

To test that dependence, relink the exact same C object in an isolated
test harness, replacing only the library implementation behind that name.
Keep the target ABI and runtime support fixed. The control adapter obeys
§4, succeeds on the same inputs, and writes `x + 2` instead of `x + 1`.
C must now return `43` and `9223372036854775810`, respectively. A local
`x + 1` with a dead reference, or a call whose result is discarded in
favor of local `x + 1`, would still return the original values. This
control specifies the behavior at the adapter boundary, not a call
instruction, relocation kind, or object layout.

The control substitutes native behavior only in the link harness; it is
not a second valid provider for the checked declaration. The ordinary
separate build must still validate and link the exact archive under §6.
The control does not change admission or establish translation validity.

### 7.2 AC-2: Single-dimension refusals

Start from fixtures with the preceding checks valid. Each row isolates the
specified check, not an earlier malformed header or stale envelope digest.

| Difference from the corresponding valid fixture | Required refusal |
|---|---|
| Supply a version-3, version-5, version-6, or version-7 companion and its matching archive, with that companion's pin | Step 1: invalid companion/profile |
| Keep L's true identities and saved exports, but supply another archive and a valid companion with that archive's digest, retaining C's original pin | Step 2: companion mismatch |
| Supply another valid saved export for the same root, leaving the companion unchanged | Step 3: saved-export digest mismatch |
| Change one archive byte, leaving the companion unchanged | Step 5: archive digest mismatch |
| Supply an export that reaches a postulate of L, with the request pinning that companion | Step 3: trust refusal |
| Supply an otherwise well-formed checked export of shape `Float → Int` in the first export table, with the request pinning that companion | Step 4: unsupported export shape |
| Exchange two entries of the second export table, with the request pinning that companion | Step 1: invalid companion/profile |
| List an export of shape `Int → Int` in the second export table instead of the first, with the request pinning that companion | Step 4: unsupported export shape |

For each field-table row below, keep the archive and saved exports fixed.
Keep the preceding checks valid: recompute `companion_hash` and use that
digest as the pin. Change the recorded native names only where stated.

| Difference from the corresponding valid fixture | Required refusal |
|---|---|
| Exchange the two field names of `Point` | Step 6: native-name mismatch |
| Rename the single field of `Meter` | Step 6: native-name mismatch |
| Omit one record entry | Step 6: native-name mismatch |
| Exchange the two field names of `Point` and rederive the recorded native names | Step 6: archive Global symbol mismatch |
| Add one field name to an entry | Step 4: field count mismatch |
| Use the same name twice in one entry, keeping the field count | Step 4: duplicate field name |
| Use a saved symbol outside the reach of the exports' declared types | Step 4: unreached field-table symbol |
| Use a reached symbol with no record body of the required form | Step 4: invalid record body |

For declaration-table refusals, keep the archive and saved exports fixed
and pin the changed companion with its recomputed `companion_hash`. In the
`hello` fixture a private helper reaches `Console`. In the charged-position
fixture, `F` has two positions, including one used in a checked constructor
field type or result index so that an all-false mask violates the lower
bound. A dependency only in another parameter's type does not witness
this refusal.

| Difference from the corresponding valid fixture | Required refusal |
|---|---|
| Remove `Console` from `hello`'s own row | Step 4: own row omits a reached effect |
| Omit the `effects` entry for an export | Step 4: missing declaration entry |
| Omit the `effects` entry for a private reached type | Step 4: missing declaration entry |
| Add an `effects` entry for a symbol neither exported nor reached from an export type | Step 4: extra declaration entry |
| Replace `F`'s charged positions by `[false, false]` | Step 4: a required position is not charged |
| Give an entry an unknown kind | Step 1: invalid companion/profile |

The `wide` control states a strict superset of the effects it reaches and
is admitted. The source-pure `big` of §4.1 is admitted with an empty row.

For the following rows, keep the saved exports and archive fixed and pin
the changed companion by its recomputed `companion_hash`. Use an export
`small` with two integer arguments and one source premise, and another
export with one value argument, one ordinary proof argument, and one
source premise, in that order. In the wrong-binding fixture, use a
`Shape` that has no other type-table binding, for example a private type
reached from `Num`, so that only the required binding is at issue.

| Difference from the corresponding valid fixture | Required result |
|---|---|
| Change `small`'s `requires` counts to `(1, 1)` | Step 4: argument 2 is not a proof |
| Change `small`'s counts to `(3, 1)` | Step 4: its type takes fewer arguments |
| Change `small`'s counts to `(2, 0)` | Step 1: invalid companion/profile |
| Add a `requires` entry for a symbol outside the `effects` population | Step 4: extra declaration entry |
| Omit `small`'s `requires` entry | Library admitted; the call with two arguments and no proof gives `K0004` |
| Replace `(2, 1)` by `(1, 2)` for the export with an ordinary proof argument | Library admitted; a call with only the value argument and no proof in scope reports two open obligations |
| Remove the type-table entry for exported `Shape` | Step 4: missing type binding |
| Bind the exported name `Num` to `Shape`'s symbol in the type table | Step 4: wrong saved symbol for the type binding |

For library dependencies, hold the companion, saved exports, and archive
of `U` fixed unless the row changes a dependency entry. Pin each supplied
companion to its own hash. In the changed-entry rows, recompute and pin
`U`'s companion hash but do not touch its saved exports or archive. These
requests refuse before link and leave no output directory.

| Difference from the corresponding valid fixture | Required refusal |
|---|---|
| Supply a rebuild of `L` with a different body and its own pin | Step 2: `Pin`, naming `U`, `L`, and both hashes |
| `U1` pins the supplied `L`, but `U2` pins another build of `L` | Step 2: `Pin`, naming `U2`, `L`, and both hashes |
| Omit `L` from the request | Step 2: `Missing` |
| Name the correct `L` after `U` | Step 2: `Order` |
| In `U` built with a different `plan`, replace its dependency pin by the hash of the supplied `L` | Step 3: comparison refuses, naming the differing `plan` and `L` |
| Omit `U`'s `library` entry for `L` but keep `L` before `U` in the request | Step 3: the library named by the saved group is not listed |
| Give the `library` entry 31 content octets | Step 1: invalid companion/profile |

The archive symbol check also distinguishes the same undefined native
name under two allowlists: when its providing library is listed it is
allowed; when that library is not listed it is refused. Isolate this at
the symbol check, not with a request that fails an earlier pin check.

A resolvable native symbol is not an acceptance criterion. A conforming
consumer reports admission refusals before invoking the linker.

#### Classes and instances

The following are required observations. Compare the library build and
its consumer with the corresponding build from source where stated.
Use `rt_native_library_classes` for the cases that need no catalog import
and `cat_rt_native_library_classes` for the catalog cases. Rows tagged
`LANG-NATIVE-LIBRARY-INSTANCES` require automatic instance export.

| Case | Required result |
|---|---|
| Export a sorting function over catalog `Ord`; give it the catalog instance in the consumer | The function is compiled in the consumer and answers as from source. |
| Export the library's public `Shows` class and a function over it; give the function an instance declared by the program | The class is registered with its fields, and the call answers as from source. `--library Shows` selects the class, not an instance of it. |
| `LANG-NATIVE-LIBRARY-INSTANCES`: use the library's own instance of `Shows` in the consumer as well as the program's instance at another head | Both calls answer as from source. |
| `LANG-NATIVE-LIBRARY-INSTANCES`: bring `Shows (List a) where Shows a`; use it at `List Int` in the consumer | The instance is available without a separate export request, resolves its premise, and answers as from source. |
| `LANG-NATIVE-LIBRARY-INSTANCES`: a public instance is reached only after adding another instance | Both are available; a one-pass selection misses the second. |
| `LANG-NATIVE-LIBRARY-INSTANCES`: a public class with a private head, and a private class with a reached instance | The first instance's name is importable; the second has no export binding even if it has an `instance` entry. |
| `LANG-NATIVE-LIBRARY-INSTANCES`: a public instance eligible for automatic export cannot be exported | The note gives the reason and says the consumer finds no such instance though it would from source. |
| Use the two different versions of `Some.Rank` from the case that otherwise answers `1007`, one in the library's body and one in source | Refuse and name `Some.Rank`. With equal versions the library consumer builds and answers as from source. |
| Use two libraries with distinct structure instances for the same class and head | Step 4 refuses the second and identifies the class, head, and both origins. |
| Library `B` reaches a record only through an instance body; library `C` reaches that same record through an export type; import `B` before `C` | `C` supplies the previously unknown field names; the consumer reads a field by name. |
| `big` reads only `size` of `Acts Bool`; its twin uses `const alias : Acts Bool = Acts_instance_Bool` and calls `(alias).go n` without stating `Console` | `big` builds with an empty row; the producer refuses the twin, naming the missing `Console` effect. The twin uses a source-accepted alias, not a `proc` call on a bound dictionary. |
| In a unit row on hand-made terms, pass on `Proj2` of an unknown dictionary while a listed instance is passed on from a field. No other path reaches an effect in one of the remaining fields. | The unknown rest forces the remaining fields of the listed instance to be followed and the effect to be found. |
| A body uses catalog `Ord Int`; separately, a body uses only a theorem resting on `ord_int_antisym` | For each, omit the declaring module import: step 3 refuses and names the module to import. Load the module itself: the program builds and reports the assumption. A same-spelled assumption with a different identity, or one supplied only by an earlier library, does not suffice. |
| `Some.A` defines `C`; `Some.Z` does not. The program root imports both and declares orphan `instance C Bool`; swap only the order of the imports | Both orders refuse with `E0047` under 33 §5.3. |
| Pass on `Proof` from `Some.Pr` without its introduction | The producer's note names `Proof.intro` and says to import `Some.Pr`; the library alone does not expose the introduction. |
| Export a function over a class with no parameter | The class and its fields are available, and the function is compiled in the consumer. An imported `instance` entry of head tag `2` supplies no instance for `where`; the public-instance note explains that limit. |

For the `class` and `instance` content round trips, the two-field class
`Acts` with marks `proc` on `go` and none on `size`, and `[Console]` on
`go`, encodes as
`u64be(2) enc("go") u64be(3) u64be(0) u64be(1) enc("Console") enc("size") u64be(0) u64be(0) u64be(0)`
(93 octets).
Its `Acts Bool` instance with row `[Console]` for `go` and an empty row
for `size` encodes as
`u64be(0) u64be(0) u64be(2) u64be(1) enc("Console") u64be(0)` (55 octets).
These counts cover the contents, not the declaration-table framing.
Use each valid head tag in a round trip before changing it in a refusal
row.

For each changed companion below, keep the saved exports and archive
fixed and pin the changed companion. Where an entry has a different
valid payload for its new tag, encode that payload too, so step 1 does
not mask the step 4 refusal.

| Difference from the corresponding valid fixture | Required refusal |
|---|---|
| Remove a class field name and its mark, adjusting the count | Step 4: class field count mismatch |
| Exchange two class field marks while the program has loaded the declaring module | Step 4: the class metadata disagrees with the existing identity |
| Change the released row for a field while the program has loaded the declaring module | Step 4: the class metadata disagrees with the existing identity |
| Remove an effect reached by an instance field from that field's stated row | Step 4: field row omits a reached effect |
| Attach an `instance` entry to a declaration whose checked type does not describe an instance | Step 4: invalid instance entry |
| For each of tags `0`, `1`, and `2`, substitute a different recognized tag that does not fit the checked type and stated parameters | Step 4: wrong head tag |
| Raise or lower by one the parameter count of `instance Odd k` whose head parameter is itself a dictionary | Step 4: too few binders for the raised count; the head is not a stated parameter for the lowered count |

The transitive-instance row (`LANG-NATIVE-LIBRARY-INSTANCES`), both
assumption controls, and the unknown-rest row guard, respectively,
against a single selection pass, leaving assumptions out of the
`module` population or comparing by spelling, and ignoring the rest
of an unknown dictionary.

### 7.3 AC-3: Exact trust lanes

Library admission requires only the applicable checks from the compiler
continuation plan (08 §5): companion binding validation (§6) and the
trust report below. The acceptance rows do not require the broader
validation campaign.

| Lane | Report contents |
|---|---|
| Checked package facts | Consumer-re-admitted saved closure and its audited assumption report, with the validated library dependency pins |
| Tested native behavior | The exact §§7.1, 7.4, and 7.5 observations for exports linked from libraries and their controls; not locally compiled bodies |
| Unavailable | Lowering pass certificates, Ken-checked validators, runtime-IR to Cranelift translation validation of the library object, native reproducibility checks, and whole-compiler proof |

The trust report gives one line per export: “linked from the library” for
the first table, “compiled here from its checked body” for a non-type
export of the second, and “a type, it has no code” for a type export.
Only the first belongs to the tested native behavior lane. The archive
digest checks the supplied bytes; the consumer does not rebuild and
compare the archive. No native byte, digest, test observation, or
monitor result enters `Σ` or upgrades a claim to `proved`.

Under **Checked package facts**, list the exports and their audited
assumptions for every library in the request, even if no source imports
it. For each dependency of `U`, add the line
`U: built with the library L, companion_hash <a>` with the validated
hash of `L`. Check both in a build whose source imports only `U`: the
report includes `L`'s exports, an `assumes` line for a reached prelude
assumption of one of them, and the dependency line.

**Premise insertion.** Compare a build from source with a build against
the library alone. Require the same names and source locations for open
obligations, none more and none fewer; `g…` numbers
inside the statements may differ. When the proof is in scope there is no
open-obligation line in either build. Include a call in a matching branch,
a call with two premises, one with an ordinary proof argument and a
premise, and a constant with a premise. Dropping the counts would make
these calls use the ordinary application rule and fail with `K0004`.

**Standalone types.** A library exporting only types has no archive
member. Use an alias `Num`, a `Shape` with separately exported
constructors, a record `Point` with a field read by name, and parameterized
types `Tree` and `Row`. The consumer can name and use them as from
source. Also check `Shape` exported beside linked `area : Shape → Int`,
making the value in the consumer, and a type `Shut` whose unexported
constructor is not importable.
With file-module sharing (§2.3), check that all 47 bindings of
`Capability.System.IO` can be requested, including passed-on prelude
bindings under the rules for those names.

### 7.4 Text and data across separately compiled objects

The following are required observations, not measurements. Compare
accepted calls with the corresponding single-graph build from source.

| Case | Required observation |
|---|---|
| A list of records, each with a large integer and a text | The list crosses in one boundary word with `word1` zero; the large integer and text are nodes in the caller's activation. |
| An empty list | Its node has `Nil`'s number and no field. |
| An instance of a data family with one constructor and no field | It is a node with that constructor's number and no field. |
| Two libraries each declare a type with the same spelling in their own source | The types are distinct and constructor numbering uses their respective package identities. Passing one type where the other is required is a type error. |
| A prelude type | The two sides use the same checked type and constructor identities. Re-admission checks the prelude declaration. |
| A type has a function field | An otherwise eligible export goes in the second export table. A consumer still refuses such a shape in the first table at step 4. |
| A `List Bytes` from process input is passed to a library that inspects it | Matching and reading work for the borrowed form as for the copied value. |
| Library `T` exports `good` on `Validation Int Int` from `Data.Sums.Validation`; program `M` imports that type from the same module | `Valid` and `Invalid` both agree with source; `good (Valid Int Int 7)` gives `7`. |
| The program reaches `Data.Sums.Validation` only by importing another file module | The result agrees with source as with a direct import. |
| Linked adapter `A` makes a `Validation` value and linked adapter `B` reads it | Both constructor arms agree with source, with and without the program's own import of the module. |
| The same two-archive crossing uses `InputChunk` of `Capability.System.IO` | The results agree with source, with and without the program's own import. |
| The library and program catalogs differ by one constructor of the reached family | Step 3 refuses before link and names the differing declaration. |
| The two catalogs exchange two equally shaped constructors of the reached family | Step 3 refuses even though the exchanged constructors have the same fields. |
| The two catalogs exchange two field names of the same reached record without changing its checked declaration octets | Step 4 refuses the field-name disagreement. |
| The two catalogs differ in a row carried by a reached function field | Step 4 refuses the effect-metadata disagreement. |
| The two catalogs differ in a function body used only by the export's body and outside both reach routes for `module` entries | The build succeeds and each side runs its own version, with distinguishable answers. |
| Libraries `A` and `B` were built against different declarations of a shared catalog type; the program does not import that module and names `A` first | The second library is refused for the disagreement and the refusal names `A` as the origin of the existing declaration. |
| `Token` of `T`'s own source and `Token` of the program are used where one type is required | The build reports two types and names their respective origins (§6). |
| A type in an inline module of `T` has the path and content of a type in a file module the program loads | The types remain different; matching symbols without the `module` kind do not authorize reuse. |
| Leave out a `module` entry for a declaration reached by another `module` entry; repin the otherwise valid companion | Step 4 refuses the incomplete module reach. |
| `Some.X` imports library `T` and `B` supplies a `module` entry for a declaration of `Some.X`; name `B` before `T` | Refuse with the advice to name `T` before `B`. That order builds. |
| The library built from `Capability.System.IO` passes on `readAt`; the program also uses `readAt` as the prelude's own | The build succeeds and reads, using the same checked prelude identity. |
| The same file-module constructor is compiled into two packages | Its number is identical in both objects, independently of their package identities. |

For the constructor-number control, use a library export that returns the
second constructor of a three-constructor type. Build that library twice,
keeping the declaring package identity and saved constructor symbols
fixed, but putting other types first in one compilation input. A consumer
matching the returned value must select the second arm in both linked
builds. Local declaration order outside that family must not affect the
match.

To distinguish a type-shape disagreement from companion and saved-export
mismatches, use two builds that differ in constructor order. The fixtures
require these distinct pre-link results:

| Input difference | Required result |
|---|---|
| Use the new archive and its companion, but bind the old saved export and its digest in that companion; pin the supplied companion | Step 4: shape mismatch, since the type strings describe the new order but the re-admitted declaration has the old order. |
| Supply the coherent new library under the old pin | Step 2: companion mismatch. |
| Exchange only the saved export, retaining the matching companion and pin | Step 3: saved-export digest mismatch. |
| Rebuild all files consistently with the new order and use the new pin | Accepted; changing constructor order is not itself prohibited. |

### 7.5 A library built with another library

In each case compare against the single-graph build from source. Supply
all required libraries in request order even when the source imports
fewer. These are required observations, not measurements.

| Case | Required observation |
|---|---|
| `U.two` calls `L.plan` twice; the program imports just `U`, then both `L` and `U` | The separate build answers as from source with either import list. |
| `L.Token` has two constructors. Make it in `L`, pass through `U`, and read in `L`; match in `U` on a token made in `L`; then match in the program on a token made in `U` | Both constructor arms agree with source at each crossing. |
| `U1` and `U2` both use `L`, and a token returned by one goes to the other | The consumer uses the same checked type and both arms agree with source. |
| `L` uses `K`, `U` uses `L`, and the program imports only `U` | The request supplies `K`, `L`, `U` in that order; the result agrees with source. |
| `U` uses `L.make` and `L.good` on `Some.Kind` without mentioning `Kind` in an export type | Compare `U` importing and matching `Kind`, with and without a program import of `Some.Kind`; also compare `U` without its own import, composing `good (make n)`. Each agrees with source. |
| `U` reads a named field of `L`'s record; the program reads it too | Both projections agree with source using the same field name on the reused record. |
| `U` calls an export of `L` that writes to the console | The observed output agrees with source. The effectful body without a native name compiles where it is used. |
| `U` uses `map plan` with `L.plan` not yet fully applied | The applications through `map` agree with source; no closure crosses a library boundary. |
| A theorem of `U` uses one of `L` | The separate build checks it against the same declaration with the same audited assumptions as the source build. |

**One definition.** For the `two` example, require the archive of `U` to
have an undefined reference to `plan`'s native name and to define only
`two`'s native export name. The archive of `L` provides `plan`. To check
use of the returned value rather than just the symbol, keep the same
program object and `U` archive and substitute a conforming test adapter
for `plan` at the link harness as in §7.1. When it adds one more on each
call, `two` returns two more on a fitting input. This is not a valid
replacement under the ordinary companion or a proof about codegen.
