---
id: RT-INTERP-DECEQ-LIST-CHECK-ALLOCATION
title: "ken run aborts at 3.5 GiB (memory allocation of 120 bytes failed) on three Bool list checks over a three-vertex graph through a DecEq (Fin n) dictionary, where the same program without the checks runs in 81 MiB. Make the checks run in bounded memory"
status: ready
owner: ergo
size: M
tier: T1
gate: architect
depends_on: []
blocks: [APP-COREUTILS-TSORT]
github: null
origin: "APP-COREUTILS-TSORT triage: row 1 SIGKILLed at 16.3 GiB (evt_2841a2qqb6h0s); capped runs 1-4 (evt_4c326f4aj4s3f); Architect split (evt_4ft9hnefsyejh); run 5 aborts (evt_a59n0e8ffc42). Measured product defect. Owned by the Ergo ring as the consumer, as RT-INTERP-INTERN-COMPOUND-COST was. Steward-framed, 2026-12-15."
---

# Bounded memory for small dictionary-driven list checks

## Objective

`ken run` evaluates `no_duplicates`, `missing` and `late` over a
three-vertex `Fin n` graph through a `DecEq (Fin n)` dictionary in memory
comparable to the same program without them (81 MiB), not 3.5 GiB.

## Settled inputs

- **Measurements.** All runs: debug `ken`, `ulimit -v 4G`, `timeout 120`,
  tsort row 1, files derived from WIP `7b4b63009`
  (`examples/tsort/tsort.ken`):
  - `ken check` of every variant: 77 MiB, about 9.5 s.
  - V-INT and V-FIN, which build no dictionary and call no `d.eq`, print
    `a b c` at 81 MiB.
  - V-PLAIN-EQ, with a computed `eq` field and `sound`/`complete` as
    Ω-typed axioms, aborts with SIGABRT at 3,522 MiB after 22.7 s.
  - Run 5 (V-PLAIN-EQ with `certify` replaced by the Architect's
    `check_text`, so no `Refl` chain, no `MkTopoOrder` and no graph index)
    aborts the same way after 21.0 s. Its stdout is empty.
- **Open axis** (ergo-implementer, evt_a59n0e8ffc42). The runs that
  completed never build the dictionary. Run 5 therefore does not separate
  list work in the three checks from constructing and projecting a
  dictionary whose Ω fields are axioms. Row 1 makes at most a few dozen
  `d.eq` calls on Fins of depth 2 or less. Either cause is an interpreter
  defect at this size.
- **Precedent.** RT-INTERP-INTERN-COMPOUND-COST and
  RT-INTERP-J-ERASED-ENDPOINT-COST are landed interpreter cost repairs.
  Check the measured mechanism against both before calling it new.

## Acceptance

- **AC-0. Attribution, then an Architect ruling.**
  - Run cut 6: run 5 with each `d.eq` replaced by a direct call to the
    function V-PLAIN-EQ puts in the `eq` field, so no dictionary is built.
    Use the same limits, one serial run.
  - Reduce the aborting case to a reproduction that does not depend on
    `tsort.ken`.
  - Name the `ken-interp` mechanism with a measurement, such as an
    allocation site or a growth curve over input size.
  - The Architect rules the repair before code changes.
- **AC-1.** The reduced reproduction is a pin in
  `crates/ken-interp/tests`, `crates/ken-cli/tests` or
  `crates/ken-elaborator`. It runs to its expected output under a stated
  memory cap well below 4 GiB. Run 5 and V-PLAIN-EQ on row 1 print `TTT`
  and `a b c` under the same cap. **Amended 2026-12-17** (Steward
  `evt_74ghmqwgg0hb9`): the CLI R1 pin stays as the end-to-end row, and
  its comments say the inherited beta rung alone passes it on this base.
  The unit pin
  `omega_erasure::tests::classifier_fallback_keeps_recursive_eq_folded_in_record_field_type`
  (Architect pin 5, `evt_3f14pmyvps3mx`) is also an AC-1 pin.
- **AC-2.** Mutation, **amended 2026-12-17** (`evt_74ghmqwgg0hb9`):
  reverting the folding fallback (`normalize_folding` back to `normalize`)
  turns the unit pin red, and restoring it turns the pin green. The pin's
  `(eq, n).1` witness refuses both raw `infer` and
  `infer_node(beta_reduce(..))`, so it measures the folding rung, not the
  beta rung. The CLI pin is not AC-2's discriminator: it stays green under
  that revert. If the Architect rules the folding rung redundant at
  exact-tip review, it comes out and AC-2 lapses with it.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- The repair changes the kernel, the erasure contract in `/spec`, or the
  trusted base.
- The mechanism is in elaboration, not evaluation. Stop and report it;
  the Steward reroutes the node to Language.
- The abort does not reproduce outside `tsort.ken`. Report the smallest
  file that does reproduce it.

Residual: every run used the debug build. An allocation failure is not a
slowdown, so this does not change the routing.

Checks: 8 fired: run 5 and V-PLAIN-EQ abort while V-INT and V-FIN
complete; the dictionary axis differs between them, so AC-0 cut 6 is
required before attribution. 4 fired: `no_duplicates` (imported),
`missing` (:641) and `late` (:659) exist at `7b4b63009`. There is no
`fin_eq` there, so cut 6 names V-PLAIN-EQ's `eq` function instead.
