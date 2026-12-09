---
id: RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH
title: "A checked resource bracket whose bind is the left operand of an enclosing ordinary bind traps natively (planned PatternMatchFailure, no runtime match case selected for Result) at the match on its outcome after a successful acquire and release; the interpreter continues. Lower the nested position so it runs natively as it does in tail position"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Recut of RT-NATIVE-DIRECTORY-BRACKET-EXIT-TRAP (N1). Its AC-0 D0 (Architect evt_3f1zxzq6y8g66) fired the frame's family stop: the trap is positional and bracket-wide, not directory-specific. Steward-filed per COORDINATION section 2."
---

# A bracket nested under an enclosing bind exits natively

## Objective

A bracket whose bind is the left operand of an enclosing bind, with a
continuation that inspects the outcome, runs natively with the
interpreter's stdout, stderr and exit status. `P-bare` and `P-dir` are
the whole-program consumers.

## Settled inputs (clean `c194ab23c` build; anchors re-checked at release)

- **The minimal pair.** In `/workspaces/ken/.scratch/architect-rulings/
  n1-d0/`, `vexitsay` (bracket bind is main's tail answer, continuation
  matches the outcome) runs natively equal to the interpreter. `vnest`
  (the same bracket bind as the left operand of `host_bind _ (λ_.
  Success)`) traps natively with rc 1; the interpreter prints
  `directory ok` and exits 0.
- **The trap.** Every trapping program decodes to one planner catalog
  entry: `RuntimeTrap { PatternMatchFailure, "no runtime match case
  selected for decl:native-program::Result" }`, minted as the default arm
  of a Result match (`erasure.rs:4281`, same text at :8056). The Result
  value reaching it carries a tag that is neither Ok nor Err.
  `intern_trap` (`planning/static_transition/joins_traps.rs`) dedups by
  code and message, so the prelude's release-response match and the
  program's outcome match share the identity; which one fires is
  unresolved.
- **The measured families.** Trap: withDirectory (body Ok and Err), withResource
  Read, withBuffer, withMapping Anonymous, in nested position. Clean: a
  failed acquire (`vabsent`), a continuation ignoring the outcome
  (`vignore`), and tail position (`vexit`, `vexitsay`, `vprocexit`).
  Family, body result, helper proc, arm effects and inline versus shared
  const were varied and do not matter. Socket, process, timer, counter
  and signal brackets are unmeasured (predicted to trap).
- **Why CI is green.** The inspected native rows (`px7f_resource_native`,
  `px10_argv_env_pipe`, `px11_datagram_receipt`) put the bracket in tail
  position or at the tail of an enclosing bracket body.
- **AC-0 ruled (Architect `evt_25ccn6tavdshx`, adopted).** The default
  arm that fires is the program's own outcome match. A parentless,
  row-bearing, owner-less (root Deferred) region forwards its release Vis
  through the enclosing ITree folds for the driver; correct with one fold,
  wrong with two or more. With an ignored outcome the defect is silent:
  native releases after the continuation runs. Repair: every row-bearing
  region settles at its S through `settle_bracket_at_source`; the driver
  route stays only for row-less regions. It is a planning change, either
  (a) a derived response owner (plans as InPlace) or (b) a Deferred row
  placement that owns the K body. Lowering-only forcing refuses N0003 on
  all ten programs. Socket shares the defect; process (InPlace) does not;
  counter and timer refuse N0001 earlier. The AC-0 lists the rows (N, I,
  T per family; process N and T only), the consumers of the seam
  including the two forced-Deferred tests in
  `px8ta_oriented_subcontinuation.rs`. No artifact census (operator,
  2026-12-07).
- **Route b corrected and parked (Architect `evt_4ce4he1ann4es`,
  `evt_6c9p44xt3tszj`; Steward `evt_5ge9wfmwb7jkv`, `evt_1p7yd5r2b71rs`).**
  Route b (K capture via `point_claim` at S, then a
  `PendingKTransferDischarge` verify relation) passed D1 and the guard
  mutation, then hit ruled stop (b) at
  `ContinuationBindingDispositionLedger::close`. Route a stopped with no
  response owner for a direct `Let` acquire. WIP `d8e9d1405` is parked.
  The Architect ruled the predicate a mixed route (`evt_6ftkt3tkj62v7`),
  then chose option 2 (`evt_2qs991r73dvfw`): the acquire takes the route
  of its K, in the Language enabler
  `RT-NATIVE-BRACKET-ACQUIRE-CONTINUATION-ROUTE`. Route b's relations do
  not land. After the enabler lands this WP releases on Runtime as AC-1
  only (below), with no further AC-0.
- **The original reproducers.** `/workspaces/ken/tmp/
  architect-tree-mirror-probes/` (`P-bare.ken`, `P-dir.ken`, `mktree.sh`,
  `nbuild.sh`). tree_mirror's walk nests brackets in this shape.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The native lowering or planner path that delivers a mis-tagged Result to
the outcome match in nested position, with rows. No kernel, surface or
spec change.

## Acceptance

- **AC-0 (D0, Architect).** First resolve which Result match takes the
  default arm (distinct trap messages or a recorded scrutinee tag in the
  D0), then rule the repair and whether it needs a runtime
  representation change. Sweep the consumers of the touched seam and
  state whether the unmeasured families share the trap.
- **AC-1 (recut, `evt_2qs991r73dvfw` section 3).** On main plus the
  enabler: per family, the nested (N), ignored-outcome (I) and tail (T)
  rows against the interpreter for withDirectory (Ok and Err bodies),
  withResource Read, withBuffer, withMapping Anonymous and socket;
  process N and T as controls; `P-bare` and `P-dir` as whole-program
  parity rows. Counter and timer belong to EVENT-COUNTER-TIMER-PARITY. A
  family row still failing on main plus the enabler is a stop to the
  Architect. A mutation reverting the repair returns the
  trap; restore it byte-identically. The capture guard mutation
  (`nearest_alias_index + 1`) reddens. The two forced-Deferred `px8ta`
  depth-2/3 tests are named with their measured base result. No census.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The repair needs a runtime representation change or a new operation,
  a new emission-owner kind or placement identity domain, or (route b)
  two emissions of the K body.
- AC-0 finds the defect outside native lowering and planning (for
  example in elaboration or the interpreter's semantics). It returns to
  the Steward with that line.

## Adopted rulings (binding over the text above)

- **Re-scope after ACQUIRE closed** (Steward `evt_6qr34pfat89vs`).
  ACQUIRE closed with no product change, so this WP no longer depends on
  it. The ledger and discharge walls on WIP `d8e9d1405` are not
  mixed-route artifacts. They go to the Architect as design questions on
  this WP. (3') stays rejected, and §1a stays at the Architect's count.
  The Architect's depth-1 closure ruling `evt_3qncmsykb5k38` governs the
  next step: measure instruction provenance first, then partition per
  instruction. No implementation before that measurement returns.
- **Forced Deferred residual** (Architect `evt_7a56nemvgxa9`). Forced
  Deferred depth 2/3 now refuse at the local pending-Vis guard (caller
  7539); supporting Deferred local settlement there is out of scope.
- **Driver-guard residual.**
  - Population: the driver arms at core.rs 7564/17493 fire only for root
    Inline-context Deferred regions (`from_plan`, per `evt_3vteb7f5tsbhy`).
  - The forced-only part of that population (Inline roots with
    `bracket_exits` owners) exists only under feature-gated test support.
    Production refuses it at planning.
  - The bounded 9/11 sample (`evt_3razg5xyk74rb`) observed zero guard hits
    but did not count planned preconditions.
  - The guard is unreached in what was measured, and reachability is
    unmeasured. It is not claimed dead.

## Residuals

- Expression rowful bracket arm (lowering core.rs caller at 17473): MEASURED
  detection gap. Reverting that arm alone compiles and leaves all 23 named
  AC-1 selections green; reverting the producer rowful arm (caller 7538) reds
  the five I rows on chronology only. No named row is claimed to witness the
  expression route, and the route is not claimed dead. The T rows are parity
  witnesses only; they stay green under both reverts.
- Static selection excludes S2570 case 1, S2045 case 1, and S4090/S4793
  case 0 on both measured tips, while live lowering emits under each case.
  The discrepancy is unexplained; these cases are not claimed dead.
  See the Architect ruling `evt_wn7h8375fr6f`.
