---
id: RT-NATIVE-LOOK-UP-BEHIND-TWO-CHOICES
title: "native-build refuses a program that looks a file up only if a name is given and then goes on: a bracket behind two matches, each with a pure arm, and a step after each"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Found by the Steward 2026-12-31 while building `examples/pwd` natively. Older than UNION-50. L1b (operator 2026-11-27)."
---

# A look-up that is made only if a name is given

## Objective

"If a name is given, look the file up; otherwise answer straight away" builds
natively and equals `ken run`, also when the look-up is the catalog's own
`target_metadata`.

## Fixed inputs (measured on main `b06034b59` and on `6d05bbbe3`)

The programs and `profile.json` are in `/workspaces/ken/tmp/look-up/`.

The refused form, with `opened` a `withResource` that is followed by one step:

```text
bind (match name { None ↦ pure; Some path ↦
        bind (match path { b"" ↦ pure; _ ↦ opened path }) k2 }) k3
```

It stops with N0001, `BoundaryCarrier`, "a carried recursive hypothesis is an
eliminated value, not a callable, so it takes no arguments, but the call
provides 1".

| Program | What differs | Native |
|---|---|---|
| `s3_step_between` | the form above | refused |
| `p3_option` | the inner half is `target_metadata` of `TreeWalk` | refused |
| `q3_bool` | a `Bool` decides in place of the `Option` | refused |
| `s1_bracket` | no inner match | builds |
| `s2_two_matches` | no `k2` | builds |
| `t2_no_last_step` | no `k3` | builds |
| `t1_outer_arm_writes` | the outer pure arm writes a line first | builds |
| `t4_inner_arm_writes` | the inner pure arm writes a line first | builds |
| `q1_entry` | a host operation in place of the bracket | builds |
| `p2_helper` | no outer match | builds |

- Every program that builds gives the answer of `ken run` for a name that
  exists, one that does not, and none.
- `examples/pwd` avoids the form with look-ups of its own.
- **Not tried:** `withBuffer` and `withDirectory` in place of `withResource`, and
  three matches in place of two.
- `RT-NATIVE-BRACKET-ARM-BESIDE-A-LOOP` is another form: a recursive function
  stands in the other arm, and the refusal is E0079.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch.

## Deliverable

AC-0, to the Architect before code: which continuation is taken for a carried
result, why a write in either pure arm changes that, and the repair. Then the
repair.

## Acceptance

- **AC-1.** `s3_step_between`, `p3_option` and `q3_bool` build and equal
  `ken run`, output and exit code, for a name that exists, one that does not,
  and none. The same holds with `withBuffer` in place of `withResource`.
- **AC-2.** A row shows the order: the bracket is released before `k2` runs,
  `k2` runs before `k3`, each once, and an arm that is not chosen opens nothing.
- **AC-3.** The seven programs that build today keep their answers.
- **Mutation.** Without the repair AC-1 is red with N0001. CI is green.

## Stop

- The repair copies `k3` into the arms.
- The release of a bracket would run at another time than under `ken run`.

Checks: 4 fired: every form is checked Ken source, and I built each one. 9 fired:
the two matches, the two steps, the two pure arms and the bracket were each
varied alone, and each one is needed for the refusal.
