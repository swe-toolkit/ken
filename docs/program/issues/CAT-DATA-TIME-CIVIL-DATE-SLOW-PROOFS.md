---
id: CAT-DATA-TIME-CIVIL-DATE-SLOW-PROOFS
title: "ken check of date takes 21.7 seconds, and four proofs of Data.Time.CivilDate take 12.2 of them: date, pr and stat pay for it"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "language-implementer 2026-12-28 (evt_76895087k08za, measured for saved modules). Steward-framed 2026-12-28."
---

# The calendar's proofs do not compute what they need not

## Objective

`Data.Time.CivilDate` proves the same statements in a fifth of the time.

## Fixed inputs

- **Measured,** processor time of a release build, for one check
  (`/workspaces/ken/tmp/language-saved/p/probe-date.log`): the module takes 17.2 of
  the 21.7 s of `ken check examples/date/date.ken.md`.

| Declaration | Time |
|---|---|
| `project_by_boundary` | 5.1 s |
| `one_century_size` | 3.4 s |
| `century_slots` | 2.3 s |
| `quarter_slots` | 1.4 s |

- **Where to look first.** `project_by_boundary` compares the boundary with a
  product of two constants, and the other three compare counts of a whole
  calendar layout. The likely cause is that the kernel computes a layout or a
  date to compare two terms that a named lemma would join. This is not measured.
- **Who imports it:** `examples/date`, `examples/pr` and `examples/stat`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

Other proofs of the same statements, or a definition that computes in fewer
steps. No statement becomes weaker, and no axiom is added.

## Acceptance

- **AC-1.** `ken check` of the module takes at most 5 s of processor time in a
  release build, and none of its declarations more than 1 s. The handoff gives the
  time of the module and of the four before and after.
- **AC-2.** The public names and their types are the same octets as before. The
  trusted base of the module does not grow.
- **AC-3.** The page says in one sentence for each changed proof why it is written
  in this way, where a reader would otherwise write the slow one again.
- CI is green.

## Stop

- The time goes into a step that no proof can avoid, and only a change to the
  kernel helps. Report the step.

Checks: 3 fired: the three examples are all importers in `examples/` and
`catalog/`. 6 fired: the four are the largest of the module by the log, not a
choice.
