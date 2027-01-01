---
id: LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT
title: "A function that says it is pure may call an effectful class field, if the class value comes out of a data type or the field is read by position"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-EFFECT-ROW-AN-INSTANCE-HEAD-HIDES-ITS-EFFECT, LANG-CLASS-READ-COPIES-THE-ENVIRONMENT, LANG-EFFECT-ROW-A-LET-IGNORES-ITS-WRITTEN-TYPE]
github: null
origin: "Architect evt_6mvvykqrwgdj4, found beside the review of records in libraries; repeated by the Steward on the compiler of UNION-46, 2026-12-29. L1b."
---

# A class value keeps its effects wherever it is stored

## Objective

`ken check` refuses the second and third function below with E0038, as it refuses
the first:

```ken
class Acts a { proc go : Int ->[Console] Int ; size : Int }

fn h1 (t : Acts Bool) (n : Int) : Int = t.go n

data D = MkD (Acts Bool)
fn h2 (d : D) (n : Int) : Int = match d { MkD t ↦ t.go n }

fn h3 (t : Acts Bool) (n : Int) : Int = t.1 n
```

A `fn` that calls something with effects is the over-claim that the effect rows are
there to stop (36 §1).

## Fixed inputs

- **Repeated,** one function to a file: `h1` ends in E0038, `h2` and `h3` pass with
  exit 0. The same data type over a `record` is refused. The files are `r1.ken`,
  `r2.ken`, `r3.ken` and `q3.ken` in `/workspaces/ken/.scratch/arch-classrow/`.
- **Cause of the first gap, by reading:** `declared_type_carried_row`
  (`crates/ken-elaborator/src/elab.rs:19173`) has arms for data types, records and
  type definitions, and none for a class. So the name `Acts` carries no row.
- **The rule is made:** `evt_1072026xyynj7` replaces the ruling before it. The
  read of a field decides, by the checked type of the base; a read by position
  releases the rows of all fields.
- **33 §5.2:** a `proc` field is a checked promise that it may have effects. A
  field without a keyword releases the row that its type writes; that is new
  with the ruling.
- **`Traversable.traverse`** in `Core.Classes.EffectfulClasses` is a `proc` field
  whose type writes no effect. The catalog must go on checking.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0 is done:** `evt_1072026xyynj7`, with the text for 33 §5.2. **One gap
stays, and is stated:** a class value used at another class of the same shape
passes the check, because the kernel compares by structure. One row shows it as
a transition sentinel.

## Acceptance

- **AC-1.** Rows for `h2` and `h3`, each E0038. A row for a class value in a record,
  in a pair, and behind a type definition.
- **AC-2.** The twins with a `fn` field in the place of the `proc` field check. So do
  the same functions written as `proc` with `visits [Console]`.
- **AC-3.** Every catalog module and example that checks today still checks. If one
  is refused rightly, that is a hard stop, with its name.
- **AC-4.** Each program answers the same from saved modules as from source.
- **AC-5.** A `let` does not lose an action that a class field performs. Each form in
  the table of `evt_3hf8qwhws6y4q` prints both lines under `ken run`, or is refused
  with a text that fits. Some forms lose the action on main today, without an error.
- **Mutations,** each red on a named row: a class carries no row; a read by position
  does not look at the field. CI is green.

## Stop

- The rule for `traverse` makes a pure use of a class in the catalog impossible.

Checks: 4 fired: all four programs were checked with the compiler of UNION-46.
