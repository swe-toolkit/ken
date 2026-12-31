---
id: LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION
title: "Ordinary code is refused natively: a recursive function that takes a data value with a function in it, although the same program with a record builds"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-ITS-TYPE-PARAMETER]
blocks: [LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME, LANG-NATIVE-DATA-THAT-HOLDS-ITS-OWN-TYPE-AND-A-FUNCTION]
github: null
origin: "foundation-implementer 2026-12-31, evt_48w223jd6rvh0: `run` of the catalog's `Dfa` stays refused with its types filled in. Steward reduced and framed it the same day. L3."
---

# A data value that holds a function

## Objective

A recursive function that takes a value of a data type with one constructor and a
function among its fields builds natively, as it does with a record. The catalog's
automata, `Dfa` and `Nfa`, and the cursor of its lexer have this form.

## Fixed inputs (compiler of `1c11a98d2`, PASSED-BY-NAME)

`run` walks a list of two numbers; `ken run` answers all programs. Programs and
`V=<label> K=<ken> LIB=<staticlib> bash c.sh NAME...`:
`/workspaces/ken/tmp/stw-dfa.WhK0/`.

| Program | What `run` takes | Native |
|---|---|---|
| `whole` | `data Box = MkBox (Int → Int → Int) Int`, read by a helper | **refused** |
| `capture` | the same, matched in `run`; its function captures a run-time number | **refused** |
| `nontail` | the same, the self-call inside the function's argument | **refused** |
| `rebuilt` | the same, a changed box at each self-call | **refused** |
| `one` | `data Fun = MkFun (Int → Int → Int)` | **refused** |
| `i_dfa` | the catalog's `Dfa Int Int` | **refused** |
| `record`, `r_rebuilt` | `whole` and `rebuilt` with `record Box { go : …, start : Int }` | right |
| `r_one` | `one` with the plain function | right |
| `norec` | `whole` without recursion | right |

- One text for all six: N0001, "a closure cannot cross the boundary: it is
  runtime-local and live-domain only, and it has no durable lane".
- **Likely place, read and not traced:** `omega_erasure/taken_apart.rs` compiles a
  recursive function a second time with the parts of a **pair** as its parameters. A
  record is a pair there. A data value is not taken apart.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether `taken_apart.rs` can take a
  constructor's fields as it takes a pair's parts, and what the kernel then checks:
  a variable of a data type is not equal to its fields by computation, as a pair is.
- **AC-1.** The six refused programs build and equal `ken run` for 0, 1 and 2
  arguments. Rows also for a type with three functions, as `Nfa` has, and for one
  with a type parameter.
- **AC-2.** `run` of the catalog's `Dfa`, imported, and `dfa_cursor_run` of the
  catalog's lexer build (`c_dfa`, `c_lex` in `/workspaces/ken/tmp/fi-tparam-ev/p/`),
  or the handoff names the next refusal of each.
- **AC-3.** A field that can fault is computed once and where `ken run` computes it,
  also if `run` never reads it.
- **AC-4.** The three controls with a record or a function keep their objects.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Not in this package

- A type with two or more constructors (`two`), and a value that is chosen while the
  program runs (`chosen`): `LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER`
  and `LANG-NATIVE-CHOSEN-RECORD-TAKEN-APART-FIRST` stand nearest.

## Stop

- It needs a run-time value for a function, that is, a closure that is stored.

Checks: 4 fired: the programs were built today on one compiler, six refused and four
controls right; `ken run` answered each. 3 fired: `Dfa`, `Nfa` and `CursorOps` were
found by a search of `catalog/` for data types with a function field.
