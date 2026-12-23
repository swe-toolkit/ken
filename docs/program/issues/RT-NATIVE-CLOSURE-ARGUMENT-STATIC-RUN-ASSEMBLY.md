---
id: RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY
title: "Native lowering refuses a closure-argument worker's static argument run word (ClosureCaptureWord::StaticArgumentRun) at six sites, so any capturing closure argument that captures a static formal cannot build natively. Assemble the run word at every site as one class, not site by site"
status: ready
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT]
blocks: []
github: null
origin: "Architect ruling evt_qh3d29tfj0ce point 3 on SPENT Step 1 (thr_3561zabp33np0): a class gap that predates SPENT; plain readRange's spent path reaches aggregates.rs:4383 at member M2 (static capture `step`, formal 5) once its unrelated refusals clear. L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-17."
---

# Assemble the closure-argument static argument run word natively

## Objective

A closure argument whose worker captures a static formal builds and runs
natively, with output equal to the interpreter's. The planner already
issues the word (`ClosureCaptureSlot::Run` →
`ClosureCaptureWord::StaticArgumentRun`, closure_arguments.rs:1633); native
lowering refuses every place it arrives.

## Settled inputs (origin/main `88768b7d0`)

- **Three of these sites still refuse on `dc7dc701c`:** checked-IH application
  (`lowering/core.rs:10590`), checked-IH transport (`:11047`) and composed
  return (`:11308`). The other three are already handled there; M0 confirms
  that with one fixture each. The lines below are at `88768b7d0`.
- **Refusal sites, all `LoweringCause::Fragment` unless noted.** The ruling
  named five; grepping the lowering tree finds a sixth (units.rs).
  - `lowering/aggregates.rs:4381`: "a boundary closure environment holds a
    closure-argument worker's static argument run word, which native
    lowering does not assemble"
  - `lowering/core.rs:10229`: checked-IH application, same wording.
  - `lowering/core.rs:10686`: checked-IH transport, same wording.
  - `lowering/core.rs:10947`: composed return, same wording.
  - `lowering/core.rs:12152`: continuation envelope, same wording.
  - `lowering/units.rs:76` (`admitted_capture_source`): "checked-IH
    captured environment: capture {ordinal} is a closure-argument worker's
    static argument run word, which has no source occurrence".
- **Silent projections of the same word.** `aggregates.rs:1008` maps it to
  `u32::MAX`; `aggregates.rs:4063` and `core.rs:12032` map it to `None`.
  Once the refusals go, these become live paths.
- **No test pins any of the six texts** (grep over `crates/*/tests`,
  `examples/`, `conformance/`). A refusal with no row cannot show that it
  was crossed.
- **The refused class is wider than its text says** (Architect
  `evt_4kjf1j5dav73v`, on `a743662ef`). A native closure captures everything
  in scope, not only what it uses. So a replaced continuation beside any
  static closure argument is refused, even when the closure never mentions
  that argument: `go f smaller n (\m. add_int m (9 : Int))` with a static
  `f` refuses. `read_range_doubling` has this shape (static `step`, replaced
  `spent`), so no `readRange` program builds natively until this WP lands.
- **One rule to add here.** `closure_argument_flow_members` accepts a member
  bound by a `let`, but only a closure written at the argument gets the
  labelled word. Treat a member whose resolved closure is not the operand
  itself as out of class. No source program reaches it today (32 probes).
- **The ruling's constraint stays.** SPENT's flow lowering reaches the 4383
  refusal before it writes any flow word for a member. This WP replaces
  that refusal with assembly; it never builds a partial record.

## Order of work

1. **M0, log-only.** Write one minimal fixture per reachable site under
   `crates/ken-cli/tests/fixtures/native_static_closure/`, and record each
   site's first refusal verbatim. Record each silent projection's
   consumer. Report to the Architect, who rules one representation for the
   run word across all six sites. A site no fixture reaches is reported
   with the shapes tried, not skipped.
2. Implement the ruled representation at every site, then parity.

## Acceptance

- **AC-1.** Each M0 fixture builds natively and exits as the interpreter
  measures, and its marker shows the run word read from the planner-issued
  role, not a physical index.
- **AC-2.** Restoring any one site's refusal reddens that site's row with
  its own text. A mutation that swaps two run-word slots reddens a row.
  SPENT's r13, r16 and r20 stay green.
- **AC-3.** The unused static `f` program above and a plain `readRange`
  program each build and exit as the interpreter does, or the handoff names
  the next refusal.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row,
  and CI is green.

## Stop conditions

- M0 finds a site no Ken program reaches: report it, with the shapes
  tried, and the Architect rules it dead or a fixture.
- The ruled representation needs a new carrier layout at a site the
  ruling did not name: stop to the Architect.
- A new first refusal after the run word: a hard stop, counted on this
  WP's own §1a.

## Hard-stop inventory

§1a count 0.

Checks: 2 fired: grepped `lowering/` for the variant at `88768b7d0`; 6
refusal arms (the ruling named 5, units.rs:76 is the sixth) and 3 silent
projections. 8 fired: no row pins any of the six texts, so AC-2 requires
one per site.
