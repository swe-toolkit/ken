---
id: RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD
title: "native-build refuses match p { MkP True _ ↦ ...; MkP False path ↦ ... } when p is known only at run time; the same program as two matches builds. tree_mirror stops there"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "verify-implementer evt_5h5cxrzc2vcns measured the refusal on tree_mirror; reduced by the Steward 2026-12-25. L1b, Linux ABI exit program (operator 2026-11-27). Steward-framed 2026-12-25."
---

# A nested pattern in front of another field

## Objective

A match whose arms split on one field of a constructor, and which has a later field,
builds natively and equals `ken run`, however the value was made.

## Fixed inputs (main `8f1564fb8`)

The refusal is `N0001`, "Closure: a closure cannot cross the boundary: it is
runtime-local and live-domain only, and it has no durable lane". Programs, `run2.sh`
and `res.txt` are in `/workspaces/ken/tmp/stw-freeze.JVi7`. All read 16 octets from
standard input, make a value `P` from them, and match on it.

| Program | The type and the match | Native |
|---|---|---|
| `f1_plain` | `MkP Bool (List UInt8)`; `MkP True _`, `MkP False path` | refused |
| `g1_field_unused`, `g3_both_named` | the same; the second field unused, or named in both arms | refused |
| `g4_int_field` | the same with an `Int` as the second field | refused |
| `h1_field_first` | `MkP (List UInt8) Bool`; `MkP _ True`, `MkP path False` | builds, equal |
| `f3_two_matches` | `MkP a path ↦ match a { True ↦ ...; False ↦ ... }` | builds, equal |
| `e2_no_confined` | on the answer of the catalog's `path_parse` | refused |
| `y4_argument` | `relative_argument` of `tree_mirror`, unchanged | refused |

- **Likely cause, read off the table and not traced:** the match on the first field
  answers a function of the fields after it, which is then applied. The value of the
  `Bool` is known only at run time, so the function would have to be carried.
- The language union with `LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL` (`f86b75cf3`)
  refuses `f1_plain` too, and so does a compiler from 2026-12-23: it is not new.
- `tree_mirror` as a whole stops with the same text on LIST-HEAD with the union.
- `RT-NATIVE-NESTED-CONSTRUCTOR-SUBPATTERN` (merged) made such patterns erase. It
  did not cover a value known only at run time.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the checked program holds for such a match,
  and where to repair it: in what the elaborator makes, when the program is prepared
  for native code, or in lowering.
- **AC-1.** The refused programs of the table build and equal `ken run`, on empty
  standard input, on `zz` and on `/a`. The others still do.
- **AC-2.** Rows with two later fields, with a nested pattern on a type of three
  constructors, and with an arm that writes to the console.
- **AC-3.** A fault in the field that is split still stops the program, and a fault
  in a field that no arm reads does what `ken run` does.
- **AC-4.** The next refusal of `tree_mirror`, or its build, is quoted, and its row
  retargeted. The repair undone, AC-1 is red. CI is green.

## Stop

- The repair would copy an arm's body for each constructor of the split field.

Checks: 9 fired: the order of the fields, the spelling and the field's type were each
changed alone. 7 fired: the function of `tree_mirror` itself was built. 3 fired: no
open node in `docs/program/issues/` has this refusal for a nested pattern.
