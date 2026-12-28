# Ken-to-Ken static library artifact contract

> Status: **DRAFT (SPEC-NATIVE-LIBRARY-CONTRACT); profile 1 = v0.**
> Stage 1 specifies the contract. Stage 2 must implement and validate the
> first separately compiled import. The `Library` target kind exists, but
> native preparation on `82739fc79` refuses it. The saved-export reader
> in [46 §1.3](46-checked-core-package.md#13-saved-export-version-0) is
> separate from Stage 2; it does not implement library emission or
> companion consumption.

## 1. Boundary

A library build produces a Linux static archive and a semantic companion
with the bound saved exports. A consumer builds against the companion and
links that archive only after validating these inputs. It does not need the
provider's source or checked-core package. The bound saved exports supply
declarations and proof terms for kernel re-admission. The archive supplies
executable code. Linking neither checks a theorem nor makes a native
realization equivalent to its checked definition.

This chapter is for Ken-to-Ken static linkage on the same bound Linux target
ABI. The adapter uses the platform calling convention internally; that does
not specify a public C ABI. Shared libraries, Rust wrappers, FFI, host effects,
package discovery, lockfiles, and cross-compilation are outside this profile.
The first build does not require changing any checked-core semantic content or
runtime representation. If Stage 2 needs either change, return the design
for a ruling rather than widening the profile.

## 2. Companion profile and identities

`(companion_kind = KenNativeLibraryCompanion, version = 1)` selects profile 1
of this kind. Version 0 had no fixity in its export entries. It is refused at
§6 step 1 as an unknown version, and no default is read into it. It is
neither an extension of the `CheckedCorePackage` fields
([46](46-checked-core-package.md)) nor an `available` native binding in
[48](48-executable-artifact-contract.md). Chapter 48 profile 1 still admits
only `unavailable` or `unsupported` in its executable native binding. None
of this chapter's admission-bearing fields is an annotation on another kind.

A companion supplies the following required fields:

| Field | Meaning |
|---|---|
| `companion_kind`, `version`, `producer`, `spec_ref`, `companion_hash` | Kind, major version, producer, specification reference, and fingerprint of this envelope excluding its own fingerprint slot |
| Provider binding | `package_identity`, `core_semantic_hash` and `artifact_hash` of the provider's package. They name the library. The package itself is not supplied and the consumer does not recompute them; `core_semantic_hash` enters the native names (§3). |
| `library_abi_profile_id` | Identity of the selected library calling convention and import profile |
| Export table | One entry per exported checked declaration: stable symbol, admitted shape, derived native name, `saved_export_digest`, and fixity |
| `native_archive_digest` | Exact native archive identity, not an object-only, extracted-content, or executable identity |
| `runtime_support_abi_identity` | Identity covering the activation services layout, `NativeIntV1`, and its arena layout |
| `target_abi_identity` | The bound target's 32-byte `TARGET_ABI_MANIFEST_HASH` value |
| `import_set` | The undefined-symbol allowlist of the bound library ABI profile |

Supply a version-0 saved-export file for each listed export. The entry's
`saved_export_digest` binds that file, not just its root. The consumer
re-admits the bound file and audits the resulting assumption report.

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
| `saved_export_digest` | SHA-256 | Every octet of the saved-export file (46 §1.3) | From each export entry to the complete file to re-admit |
| `native_archive_digest` | SHA-256 | All bytes of the archive file, unchanged | From the companion to the archive that the consumer will link |
| Native-name digest | SHA-256 | Canonical export-name preimage in §3 | From provider identity, export, and ABI shape to the native symbol |
| `companion_hash` | SHA-256 | Canonical companion fields below, excluding `companion_hash` | From the envelope to its provider, export, ABI, and archive bindings |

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
3. `enc(library_abi_profile_id)` and the export table. Encode the table as
   its `u64be` entry count followed by entries sorted by the byte order of
   their canonical stable-symbol encodings. Each entry contains that
   encoding, then the declared shape as an argument count and encoded type
   strings (the grammar of §3 steps 7–9), then `enc` of the recorded name,
   the 32 raw bytes of `saved_export_digest`, and the export's fixity: `enc`
   of `infixl`, `infixr` or `infix`, then `u64be` of its precedence, 0 to 9.
   The fixity is always given; without a declaration it is `infixl`, 9
   (32 §6). Another word or a larger precedence is an invalid field. A
   claimed shape can be encoded before its admission is decided at §6 step 4.
4. The 32 raw bytes of `native_archive_digest`, then `enc` of the runtime
   support ABI identity string and the 32 raw bytes of `target_abi_identity`.
5. The `u64be` import count followed by each symbol name as `enc`, in
   ascending UTF-8 byte order.
6. The annotations count as `u64be` followed by entries in ascending UTF-8
   key byte order, each as `enc(key)` then `blob(value)`. A missing map
   uses the empty-map encoding. Values are not interpreted in validation,
   but their canonical bytes participate in the envelope digest.

Duplicate keys or symbols in a collection are invalid. Canonical ordering is
not evidence that a field's value is correct. Verify the supplied envelope
fingerprint and perform the independent checks in §6.

## 3. Export identity and native name

The export is the package- and module-qualified stable declaration symbol
from 46 §3.2, checked against the saved-export root at §6 step 3. The
native name is not an independent export name. Compute it from these
bytes in order:

1. `enc("KenNativeLibraryExportName")`.
2. `u64be(0)`, the name scheme version.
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

Steps 7–9 encode the admitted shape; there is no separate shape string.
Each type string is exactly `Int` or `Bool`. The symbol is the ASCII prefix
`ken_lib_v0_` followed by 64 lowercase hex digits of the SHA-256 digest of
those bytes, for 75 bytes in total. The consumer recomputes it. A different
provider semantic fingerprint changes the input to this derivation; neither
a matching name nor linker resolution replaces pre-link validation. The
saved-export digest binds the file for re-admission; it does not change
this native-name preimage.

Each library object defines the Global adapter for its export. That adapter
calls the export's checked target lowered within that object. The target's
whole native closure and any helper copies stay Local, including internal
unit names whose ordinals have no semantic identity. The object defines no
other Global, no `main` or `ken_nc23_entrypoint`, and no initializer section.

## 4. Callable shapes and carrier layout

The admitted shape is a public, closed, non-polymorphic, non-dependent,
effect-free function `T1 → … → Tn → R`, with `n ≥ 1` and only `Int` and
`Bool` as parameter or result types. The checked declaration must meet
that restriction; a proof binder is not admitted by erasing it. The export
shape must also match the erased callable. Providers cannot emit other
shapes; consumers refuse them in the unsupported lane of 48 §9, not as
unavailable evidence. This excludes `Nat`, other inductives, fixed-width
integers, floats, `Char`, `String`, `Bytes`, records, closures, higher-order
arguments, type and class dictionary parameters, effects, and zero-argument
constants.

The version-0 adapter uses the bound target's platform C calling convention:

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
- Status 0 means the adapter wrote the result. Any nonzero status is a
  trap and leaves the result unspecified. The diagnostic mapping of
  nonzero statuses does not decide a verdict and is left to Stage 2.

Besides the caller's services pointer, the seam carries only arguments,
the result, big-Int limbs by reference through that arena, and trap status.
No closure, frame, host-dispatch context, or Ken heap object crosses.

## 5. Runtime ownership and archive boundary

The consumer executable is the sole owner of the boundary store,
activation, services block, and process frame. Its generated stub creates
and destroys them and its link includes `libken_runtime_support.a` exactly
once. The library receives caller services, not a second runtime. A big
Int allocated by the library lives in the caller's activation arena and
cannot outlive it. Local helper copies may share that arena only under the
same runtime-support ABI. The consumer must match both the runtime-support
ABI identity and target ABI identity against its own.

The archive contains only the companion-bound library objects. They have
no mutable globals, initializers, or runtime-support members. Local
read-only data is allowed. The defined Global-symbol set must be exactly
the set of derived exports, with a unique definition for each. Undefined
symbols must be a subset of the bound profile's import set. The set is
fixed by the supported ABI profile, not by what an individual producer
chooses to put in the companion. For `ken-library-static-v0` the set is:
`free`, `ken_activation_v1_cstack_pop`, `ken_activation_v1_cstack_push`,
`ken_activation_v1_cstack_top`, `ken_activation_v1_loop_head`,
`ken_activation_v1_record_region_capacity`, `ken_text_v1_nfc`, `malloc`.
No host-dispatch import (including `ken_host_dispatch_v1`), selected-call
import, or transitive native library import is admitted. A consumer can
have its own Local copy of code from a shared checked dependency. A library
whose closure uses another separately compiled library is outside this
profile.

## 6. Consume before link

For each library the build request supplies the companion and the expected
`companion_hash`, obtained independently of the supplied files. It covers
every other field, the archive digest and the saved-export digests among
them. A pin of the provider's identity and meaning alone would admit a
foreign archive under a companion written for it.

A missing pin, companion, saved export, or archive, and any failed check
below, refuse before linking; they do not cause source fallback or local
recompilation of the export. Apply the checks in this order:

| Step | Check | Refusal class |
|---|---|---|
| 1 | Validate companion kind, version, required field encoding, and `companion_hash`; require the supported library profile | Invalid companion/profile |
| 2 | Compare `companion_hash` to the pin | Companion mismatch |
| 3 | Read every listed export using 46 §1.3 and the digest from the companion, verify its root, and audit the reader's assumption report: an assumption of the consumer's own prelude is reported, any other is refused | Saved-export, root, or trust refusal |
| 4 | Verify that every declared export has an admitted shape matching the checked declaration | Unsupported export shape or shape mismatch |
| 5 | Recompute SHA-256 over the exact archive bytes to be linked and compare to the companion | Archive digest mismatch |
| 6 | Check target and runtime-support ABI identities and the profile import set, recompute the derived export names, and validate the archive members and their Global and undefined symbol sets | ABI, export binding, or symbol-set refusal |

A format check at step 1 can encode any well-formed declared shape; it
must not decide whether a type spelling or arity is admitted. That decision
belongs to step 4. Name derivation applies only to an admitted shape.
At step 3, the expected root of the saved export is the export entry's
`decl` symbol with its package component replaced by `source`. Check that
root after re-admission. The consumer uses the checked saved root and its
closure, not archive bytes or a decoded body view alone. Keep admission
provisional until all checks and applicable provenance and policy checks
under 63 §3 succeed. The link uses the same archive bytes checked at step 5.
Using saved-export admission at the companion boundary and linking the
library objects are Stage 2 work, not present behavior.

The consumer gives each export the fixity of its entry, as an import from
source does (33 §6). No step recomputes it, because a saved export holds
checked terms and these have no fixity. It is the provider's declaration,
bound by `companion_hash` and the pin.

## 7. Acceptance observations for the first import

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
| Keep L's true identities and saved exports, but supply another archive and a valid companion with that archive's digest, retaining C's original pin | Step 2: companion mismatch |
| Supply another valid saved export for the same root, leaving the companion unchanged | Step 3: saved-export digest mismatch |
| Change one archive byte, leaving the companion unchanged | Step 5: archive digest mismatch |
| Supply an export that reaches a postulate of L, with the request pinning that companion | Step 3: trust refusal |
| Supply an otherwise well-formed checked export of shape `List Int → Int`, with the request pinning that companion | Step 4: unsupported export shape |

A resolvable native symbol is not an acceptance criterion. A conforming
consumer reports the refusal before invoking the linker.

### 7.3 AC-3: Exact trust lanes

The first import requires only the narrow checks from the seven work areas
of the compiler continuation plan (08 §5): context-sensitive companion
binding validation (§6), the trust report below, and the negative rows in
§7.2. It does not require the broader validation campaign.

| Lane | Report contents |
|---|---|
| Checked package facts | Consumer-re-admitted saved closure and its audited assumption report |
| Tested native behavior | The exact AC-1 observations for the linked run and its single-graph control |
| Unavailable | Lowering pass certificates, Ken-checked validators, runtime-IR to Cranelift translation validation of the library object, native reproducibility checks, and whole-compiler proof |

The archive digest checks the supplied bytes; the consumer does not rebuild
and compare the archive. No native byte, digest, test observation, or
monitor result enters `Σ` or upgrades a claim to `proved`.
