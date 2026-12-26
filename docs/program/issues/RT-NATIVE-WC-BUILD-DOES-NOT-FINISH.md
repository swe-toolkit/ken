---
id: RT-NATIVE-WC-BUILD-DOES-NOT-FINISH
title: "ken native-build on examples/wc neither builds nor refuses: 51 minutes of processor time with no answer. Find the cause and make the build finish, with a program or a refusal"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-WC-DROP-IN]
blocks: []
github: null
origin: "Found by ergo-implementer in APP-COREUTILS-WC-DROP-IN (evt_5h75ecgexj79p); node asked for by the Architect (evt_3m0v1xnbpmhft). Steward-framed 2026-12-23."
---

# A native build that never answers

## Objective

`ken native-build examples/wc/wc.ken.md` finishes, with a program or with a
named refusal, in a time like that of the other tools.

## Fixed inputs (measured 2026-12-23, `wc.ken.md` at `f8a80ad4c`)

- Stopped after 51 minutes of processor time, with memory steady at 370 MB. The
  same compiler refuses `examples/cat` with `E0079` after 80 s.
- Without the option loop there was still no answer after 10 minutes.
- `ken check` and `ken run` read the same program in about 12 s, so the time is
  spent after elaboration.
- **Not the cause:** the depth of the loop over standard input. That loop calls
  itself twice per level at a constant depth of 54. With the depth set to 0, 2
  and 5, the build still had no answer after 100 s.
- **A second program:** `examples/mv` at `06d23e108` does not finish either. Its
  cut is in `/workspaces/ken/tmp/ergo-implementer-scratch/mv/`.
- **A related limit:** the native build of `kv_service` passes 12 GB of memory
  on main after about 11 minutes. State whether it is the same cause.
- Programs, compiler and logs: `/workspaces/ken/tmp/wc-native-build/` (`d0`,
  `d2`, `d5`).

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

1. The smallest cut of `wc.ken.md` that still does not finish, and which stage
   it is in.
2. That stage's work at two or three sizes of the cut, as a count and not only
   as a time.
3. The repair, at the stage that repeats the work.

## Acceptance

- **AC-0 (Architect).** Rules the repair from the first two results.
- **AC-1.** The cut, `wc.ken.md` and `mv.ken.md` all finish. If one is then
  refused, the refusal is recorded by name and is not this package's to repair.
- **AC-2.** A row counts the stage's work at two sizes of the cut and fails if
  it doubles for each added piece.
- **AC-3.** Undoing the repair makes AC-2's row fail. No program that builds
  today is refused. CI is green.

## Stop

- The cause is a limit on program size that no landed tool shares. Report the
  measurement; do not add a time limit in its place.

Checks: 7 fired: the first suspected cause was tested alone and is not it. 8
fired: a time limit on the build would also "finish", so AC-2 counts work.
