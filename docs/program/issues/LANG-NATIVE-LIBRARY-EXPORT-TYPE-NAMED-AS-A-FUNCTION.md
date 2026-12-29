---
id: LANG-NATIVE-LIBRARY-EXPORT-TYPE-NAMED-AS-A-FUNCTION
title: "A library build refuses an exported function whose declared type is a name for a function type, if it answers a record or a pair"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES]
blocks: []
github: null
origin: "Architect evt_7dbyssz5crmnx, beside the ruling on records in libraries; narrowed down by the Steward 2026-12-29. Compiled libraries (operator 2026-12-27). L1b."
---

# The name of a function type is as good as the type

## Objective

A library exports `g` below, as it does when the type is written out:

```ken
record Hidden { a : Int, b : Int }
pub fn hide (n : Int) : Hidden = { a = n, b = 2 }
pub def Handler = Int → Hidden
pub const g : Handler = λn. hide n
```

## Fixed inputs (`4289ada48`)

`native-build --library g`, programs in `/workspaces/ken/tmp/stw-fnret.abM8/`:

| `g` | result |
|---|---|
| as above, or `= hide` (`m1`, `l5`) | refused, E0075, "pair body has no package-owned expected record/Sigma type" |
| through a name for `Int → ((_ : Int) × Int)` (`m2`) | the same |
| the type written out as `Int → Hidden` (`l1`, `l2`), or a `fn` (`l3`) | builds |
| through a name for `Int → Int` (`l4`) or for a function to a data type (`m3`) | builds |
| `Int → R2` with `def R2 = Hidden` (`m5`) | builds |
| `Handler` inside a function that is not itself of that type (`m4`) | builds |

- **A program with `main` is not hit.** Five programs that keep such a function,
  pass it on or answer with it build (`q1` to `q5`), and two of them (`s1`, `s2`)
  equal `ken run`.
- **Where:** `decode_supported_record_sigma_construction` in `checked_core.rs` gets
  no expected type. The declared type is a name there, so the walk under the `λ`
  finds no function type to take the answer's type from.
- `LANG-NATIVE-PAIR-FROM-A-MATCH-ARM` has the same message from another place, the
  arms of a match.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `m1`, `m2` and `l5` build, and a program that imports them answers as the
  build from source does. A name for a name and one with a parameter
  (`def To (a : Type) = Int → a`) are rows.
- **AC-2.** The declaration keeps its type as written: no hash, native name or type
  string of a library that builds today changes.
- **AC-3.** In `rt_native_library_names`, the program's own record `M` lists its
  fields in another order than the library's, so that a reading by position fails.
- **Mutation.** Without the unfolding all rows of AC-1 are refused. CI is green.

## Stop

- The decoder would have to reduce a type that needs more than unfolding a name and
  applying it to its arguments.

Checks: 7 fired: seven neighbours build, so only a name for the function type
together with an answer that is a pair is refused. 6 fired: 20 programs were tried,
10 of them with `main`.
