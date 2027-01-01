---
id: LANG-NESTED-PATTERN-ANSWER-OF-A-PARAMETER-TYPE
title: "A pair pattern or a literal two constructors deep is refused if the answer's type is a type parameter"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NESTED-PATTERN-CATCH-ALL-READS-THE-WRONG-NAME]
blocks: []
github: null
origin: "foundation-implementer 2027-01-01, evt_528by875b4vcg, found beside LANG-NESTED-PATTERN-CATCH-ALL-READS-THE-WRONG-NAME. Steward-framed the same day. L1b."
---

# A pattern two deep in a generic function

## Objective

Both functions are accepted and give the answer of the flat match:

```ken
fn two (b : Type) (d : b) (o : Option (Option ((x : b) × b))) : b =
  match o { None ↦ d; Some None ↦ d; Some (Some (x, y)) ↦ x }        -- K0004

fn lit (b : Type) (d : b) (e : b) (o : Option (Option Int)) : b =
  match o { None ↦ d; Some None ↦ d; Some (Some 5) ↦ d; Some (Some _) ↦ e }   -- E0060
```

## Fixed inputs

- **The refusal is loud** and older than the repair of the catch-all.
- **Accepted today:** the pair one constructor deep, and a name in place of
  `(x, y)` two deep.
- **Likely cause, by reading:** `compile_tuple_column`, `compile_record_column`
  and `compile_literal_column_once` in `elab.rs` lift the answer's type by
  `real_depth_so_far`. That counts the visible columns, but not the hidden
  binder of each split or the recursive results. `matrix_telescope_depth` has
  the number.
- **Programs:** `/workspaces/ken/tmp/fi-catchall-ev/p/o_f.ken` and `o_lit.ken`,
  with the wanted answers in `*.want`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Both programs, and a record pattern in the place of the pair, give
  the wanted lines; each also three constructors deep, and with an answer type
  that depends on two parameters.
- **AC-2.** The generated matches of `lang_names_in_every_kind_of_pattern` run
  with an answer of a parameter type too.
- **Mutation.** The old depth in each of the three places turns a row of its own
  red. CI is green.

## Stop

- A program that is accepted today is refused, or changes its answer.

Checks: 4 fired: the pair form was run with the old and the repaired compiler,
the literal with the repaired one only. 2 fired: the cause is by reading.
