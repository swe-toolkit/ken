---
id: RT-NATIVE-NESTED-INDUCTIVE-RECURSION-TRAP
title: "A recursive member over a program-declared nested inductive (data Tree = Node : Nat -> List Tree -> Tree) native-builds, then the binary traps with a planned runtime trap token (rc 1) where ken run exits 12. Build success with a wrong run is the worst native failure. Lower the recursion correctly, so the t-rows run with exec = run"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect PARTIAL-RECURSIVE AC-0 D0 evt_5e2553k7nktst section 5: pre-existing, independent of partial application. tree_mirror's directory tree is a nested inductive. Steward disposition evt_dkx11xzempcz. Steward-filed per COORDINATION section 2."
---

# Recursion over a nested inductive runs natively

## Objective

A natively built program whose recursive member walks a program-declared
nested inductive (a constructor carrying `List Tree`) runs and reports
what the interpreter reports, instead of trapping after a successful
build.

## Settled inputs (main `4eef4e7e6`; anchors re-checked at release)

- **The defect.** Rows t0, ta, tg and th in `/workspaces/ken/tmp/pri-d0/`
  native-build rc 0; the binary prints "ken native trap: planned runtime
  trap token" and exits 1, where `ken run` exits 12. No partial
  application is involved; the eta twin t2e traps the same way.
- **Controls.** td and te (non-recursive Tree access) and tf (fuel
  recursion over `List Nat`) run with exec = run. The fault needs both
  recursion and the nested inductive.
- **Why CI is green.** No native row recurses over a program-declared
  nested inductive.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The native planning or lowering path that plans the trap token for this
shape, with rows. No kernel, surface or catalog change.

## Acceptance

- **AC-0 (D0, Architect).** Locate which match plans the trap and why
  the nested position reaches it; rule the repair.
- **AC-1.** t0, ta, tg and th as rows with exec = run, and td, te, tf
  kept as controls. A mutation reverting the repair returns the trap;
  restore it byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The repair needs a runtime representation, kernel or interpreter
  change.
- AC-0 finds the interpreter, not native, is wrong.
