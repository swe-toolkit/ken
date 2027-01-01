---
id: LANG-EFFECT-ROW-AN-INSTANCE-HEAD-HIDES-ITS-EFFECT
title: "An effect that only the head of an instance names is released by no read: a let loses the action, and a pure function performs one"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT, LANG-ACTION-BEHIND-A-PLAIN-ARROW-IS-LOST]
blocks: []
github: null
origin: "Adversary evt_31a2ewez8py58 on UNION-87. Steward-framed 2027-01-01. L1b."
---

# An effect in the head of an instance is seen by every read

## Objective

This program prints `class` and `two`, or is refused. Today it prints `two` only:

```ken
def Deed = Int →[Console] HostIO ReadOnly Unit
class Runs a { act : a ; rz : Int }
instance Runs (Int →[Console] HostIO ReadOnly Unit) { act = acts ; rz = 1 }

proc h (n : Int) : HostIO ReadOnly Unit where Runs Deed visits [Console] =
  let u = d.act 1 in say "two"
```

And `fn h (n : Int) : HostIO ReadOnly Unit where Runs Deed = d.act 1`, which
performs an effect that it does not name, is refused with E0038.

## Fixed inputs

- **Repeated by the Adversary** under `ken run` on UNION-87 and UNION-86, two of
  the programs also natively, with the same output. The programs are in
  `/workspaces/ken/tmp/adversary-scratch/instance-head-carries-an-effect-that-no-read-releases/`
  (`run.sh KEN`). Copy the folder before you run it.
- **Six wrong forms:** the dictionary of a `where`, the same through a pattern, a
  class value that a function returns, one in a field of a returned record, the
  pure function above, and a `where` that writes the head with a plain arrow.
- **Right today:** the same value as a parameter `(t : Runs Deed)`, and a class
  that writes `[Console]` in its field.
- **Cause, by reading:** the check of an instance
  (`compute_ordered_field_values` in `crates/ken-elaborator/src/elab.rs`) lets a
  field perform its own row joined with the row of the head. The read
  (`note_class_read`) releases only the row that the text of the class writes,
  which is empty for `act : a`.
- **The rule stands in 33 §5.2:** reading a field by its name releases that
  field's row, wherever the class value comes from.
- **A repair that only adds the row written at the `where`** leaves the sixth form.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0 is done:** `evt_3agrmpg2frsz9`. An instance may not do what its class does
not write, whatever its head says. The ruling holds the change in `elab.rs`, the
text of the refusal, the paragraph for 33 §5.2 (a commit of its own) and the rows.

- **The conformance case** `instance-field-row-joins-head-row-per-field` states the
  old rule. The conformance-validator changes it. Its second point, that the effect
  of one field does not spread to a pure sibling, goes on with a class that writes
  the effect.
- **The row "The head says it"** in `class_read_releases_its_row.rs` is refused now.
  Its twin is a class that writes the effect.

## Acceptance

- **AC-1.** Refused with the text of the ruling, one row for each head: the arrow
  written out, by its name, as a plain arrow, a data type, a record, a `Box` and a
  `List` that hold the arrow.
- **AC-2.** The six forms with a class that writes the effect: five print `class` and
  `two`, and the pure function is refused.
- **AC-3.** Accepted, with fields that have no keyword: an instance that joins two
  actions into one, and a pure value of a type that can hold an action.
- **AC-4.** Every catalog page and example that checks today still checks.
- **AC-5.** One row of AC-1 and one of AC-2 answer the same from saved modules.
- **Mutation:** with the head joined again, every row of AC-1 is red except the plain
  arrow, which is refused today.

## Stop

- An instance of AC-3, or a page of the catalog, is refused.

Checks: 2 fired: the check of an instance and the read build the row in two
places, and only one joins the head (Adversary, by reading).
