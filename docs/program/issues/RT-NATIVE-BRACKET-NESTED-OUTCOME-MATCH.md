---
id: RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH
title: "A checked resource bracket whose bind is the left operand of an enclosing ordinary bind traps natively (planned PatternMatchFailure, no runtime match case selected for Result) at the match on its outcome after a successful acquire and release; the interpreter continues. Lower the nested position so it runs natively as it does in tail position"
status: ready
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
- **The census.** Trap: withDirectory (body Ok and Err), withResource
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
  `px8ta_oriented_subcontinuation.rs`, and the artifact census.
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
- **AC-1.** For each of the four measured families, a nested row against
  the interpreter and its tail-position control; `P-bare` and `P-dir` as
  whole-program parity rows. A mutation reverting the repair returns the
  trap; restore it byte-identically. The artifacts of programs that build
  on base are unchanged except where AC-0 names the change.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The repair needs a runtime representation change or a new operation,
  a new emission-owner kind or placement identity domain, or (route b)
  two emissions of the K body.
- AC-0 finds the defect outside native lowering and planning (for
  example in elaboration or the interpreter's semantics). It returns to
  the Steward with that line.
