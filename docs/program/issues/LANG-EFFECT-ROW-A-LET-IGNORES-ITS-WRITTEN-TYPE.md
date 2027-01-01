---
id: LANG-EFFECT-ROW-A-LET-IGNORES-ITS-WRITTEN-TYPE
title: "A let with a written type is refused when its record holds a name from a tuple pattern on a class value, though it performs nothing"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT]
blocks: []
github: null
origin: "Adversary evt_r5c5xfexey7y on UNION-87. Steward-framed 2027-01-01. L1b."
---

# The written type of a let counts

## Objective

This `let` holds two numbers and is accepted, as it was before UNION-87:

```ken
class Says a { proc say_it : Int →[Console] HostIO ReadOnly Unit ; size : Int }

match t { (_, size) ↦ let p : Nm = { a1 = size, b1 = 2 } in .. }
```

Today it ends in "E0038: cannot infer record literal type without an expected named
record type". The type is written, and nothing is performed.

## Fixed inputs

- **Repeated by the Adversary** under `ken run` on UNION-86 (right) and UNION-87
  (refused). Three programs are refused: `number-in-a-record`,
  `number-beside-a-proof` (`(size, Refl)`, E0027) and
  `pattern-field-in-a-record`. The folder is
  `/workspaces/ken/tmp/adversary-scratch/record-beside-a-class-pattern-is-refused/`
  (`run.sh KEN`). Copy it before you run it.
- **Three twins are right** on both: the field read by its name, the number alone,
  and the type written on the value instead of on the name.
- **Cause, by reading:** each name of the pattern releases the rows of all fields
  (`enter_arm_latent` in `crates/ken-elaborator/src/elab.rs`), so the `let` may
  perform. `prepare_performed_let_rhs` then infers the value without its written
  type. `only_class_reads_perform` gives the written type back only if no row is
  left without the noted reads, and the names of the pattern keep theirs.
- **Already decided:** `evt_7kk8e63qabpa6` (a record that holds a procedure) and
  `evt_54xkhmadwt1y5` (`let a = g 1` behind a tuple pattern).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

A value whose written type holds no action is checked against that type. If the
ruled text does not settle which values these are, ask the Architect first, with
the three programs.

## Acceptance

- **AC-1.** The three programs give the answers of UNION-86. One row for each.
- **AC-2.** `let a = g 1` behind such a pattern still performs, and the rows of
  `class_read_releases_its_row.rs` and `class_field_action_in_a_let.rs` stay green.
- **AC-3.** A record with a written type that does hold an action, and a `let` that
  names it and does not use it, are refused as they are now.
- **Mutation,** red on a named row: the written type is left out again.

## Stop

- An action is lost, or a pure function may perform one, after the repair.

Checks: 2 fired: `only_class_reads_perform` has one caller (Adversary, by reading).
