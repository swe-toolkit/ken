---
id: LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES
title: "A program cannot name a record or another defined type of a compiled library, nor read a field by its name, though the same program builds from source"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-CHECKED-CORE-HASH-COVERS-TEXT-CONSTANTS]
blocks: [LANG-NATIVE-LIBRARY-EXPORT-TYPE-NAMED-AS-A-FUNCTION, LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS]
github: null
origin: "Adversary evt_3kajkv8sfjz5t (hunt of UNION-41), point 1. Compiled libraries (operator 2026-12-27). Steward-framed 2026-12-28. L1."
---

# A library names its records too

## Objective

A program that imports a compiled library uses the library's public records and
defined types as it does when it is built from source.

## Fixed inputs (`8ddd9377a`)

The library has `pub record Point { x : Int, y : Int }`,
`pub fn point (n : Int) : Point` and `pub def Pair2 = (_ : Int) × Int`.

| The program | From source | With the library |
|---|---|---|
| `(point n).x` | right | E0038, "not a known named-field owner" |
| `import L (Point, ..)` with `let p : Point` | right | E0012, unbound `L.Point` |
| `({ x = n, y = .. } : Point)` as an argument | right | E0012, unbound `L.Point` |
| `import L (Pair2, ..)` | right | E0012, unbound `L.Pair2` |
| `(point n).1`, or the value handed back | right | right |
| a `data` type, named and matched | right | right |

- The library builds without a word about the names that it leaves out.
- **Producer:** `compiler_driver/native_library.rs` lists a public name only if it is
  a data type. **Consumer:** `install_library_unit` in `modules.rs` publishes data
  types only, and no field names.
- **Contract:** 49 §2.3 asks for the names "just as it would for a source import",
  but its list has "data types and constructors" only. §4.1 admits the values as
  pairs.
- Programs:
  `/workspaces/ken/tmp/adversary-scratch/library-does-not-name-its-records/`.
- **The identity does not see the field names.** Two libraries whose record has its
  fields in another order, or a field renamed, have one `core_semantic_hash`, one set
  of native names, one archive and equal type strings. `record_sigma_metadata` and
  `class_instance_metadata` (`checked_core.rs`) are in the hash, but
  `emit_package_with_libraries` never fills them. 46 §5.1 asks for them. Programs:
  `/workspaces/ken/tmp/adversary-scratch/fields-change-places-same-identity/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## AC-0 (Architect), before code

- What the companion says about such a name: the definition, the parameters, and the
  fields with their order; and how the consumer checks it against the type strings of
  the exports.
- Whether a name of a function type, or one with a parameter, is in this package.
- What the producer does with a public name that it cannot list: it says so, by name.
- Whether the two lists of field names are filled for every package, and what that
  does to saved modules and saved exports.
- The new version of the companion, and the sentences of 49 §2.3 (the Spec enclave
  writes them; the Steward passes them on).

## Acceptance

- **AC-1.** Each program of the table builds with the library and equals the build
  from source and `ken run`. A record inside a data type and one inside a list are
  rows.
- **AC-2.** A library whose record has its fields in another order, or under other
  names, than its companion says is refused before linking.
- **AC-3.** A private record still crosses unnamed, and the program cannot name it.
- **AC-4.** An error about a constructor that the library does not export names it as
  the build from source does. Today it says `<ctor_g905>`; the names are in
  `PublicType.constructors` of `library_import.rs` (Adversary `evt_3s2n8med35agj`).
- **AC-5.** The two libraries whose record differs only in the order or the names of
  its fields get different native names. So does a pair that differs so in a class.
  The hash's list of changes has a row for it.
- **Mutation.** The producer lists data types only: the first row of the table turns
  red. CI is green.

## Stop

- The kernel would have to learn field names.

Checks: 2 fired: both makers of the names, the producer's table and the import, were
read by the Adversary; neither has a path for a record. 8 fired: the same record,
declared again by the program, passes, so the values are not at fault.
