---
id: LANG-NATIVE-NONTAIL-IH-RETURNING-CALL
title: "A carried induction hypothesis used in non-tail position (the argument of a fold-rebuilt floor ITree::Vis, px10 argv_pipe origin 1714/1720) is refused closed by LIFTED-IH C at core.rs:16322, because native lowering can only jump back to the loop. Give the recursor a callable target so a non-tail IH use becomes a call that returns, with tail position judged against the recorded entry continuation"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NESTED-LIFTED-IH-NATIVE-USE]
blocks: []
github: null
origin: "Architect ruling (c) evt_7mgvdw1dkqjt1 on LIFTED-IH C: the origin-1714 Vis re-entry refuses, px10 acceptance is rescoped, and this follow-on carries inventory entry 8, the §1b predicate and Research's witness row (evt_4ws34d8ghzbmm). Steward-filed per COORDINATION section 2."
---

# Non-tail IH uses lower as a returning call

## Objective

The px10 rows that LIFTED-IH C refuses at `core.rs:16322` native-build
and run with exec = run. A non-tail use of a carried IH becomes a call
to the recursor that returns its value to the local continuation; it is
never a jump back to the loop.

## Settled inputs

- **The refusal.** C keeps a fail-closed refusal at `core.rs:16322` for
  an IH re-entry whose local continuation is not the loop's entry
  continuation. Measured at f8e457181 (Language evt_3vg60n2mxe7rc):
  ten px10 tests and probes P2 and P9 refuse there with the
  CarriedSelfResumption diagnostic and no artifact. The list is in
  `LANG-NESTED-LIFTED-IH-NATIVE-USE` (px10 rescope). Origin 1714 is
  measured only for `px10_g_erasure_argv`; do not assume it for the
  others.
- **Inventory entry 8.** The carried IH is the argument of a
  fold-rebuilt floor `ITree::Vis` (origin 1720). Entry 1714 continues
  with `IHReturn → ConstructArgument(Vis, 1720) → ResumeOuter(14, 15)`,
  not the entry's `Active(13, 14)` (Language evt_3jstypfj2k8xr).
- **§1b predicate.** Entries 6, 7 and 8 judged tail position from the
  local continuation's spelling. The closure is to record the entry
  continuation at active entry and judge tail position against it.
- **Not in scope: morphism fusion.** Treating the Vis op as already
  performed needs a causal link from a carried op to its dispatch, which
  the lowering record does not have (Architect evt_7mgvdw1dkqjt1). Do not
  build it here.
- Base today prints the correct 85 bytes on argv_pipe without proof
  that the jump is lawful. That output is not evidence for this WP.
- **Main's parity-green is not evidence either (M2, evt_an4b0n7yjm02).**
  At main `655f66225`, a trap in place of the active self-resumption
  jump never fired on `checked_ih_direct_application_drop_call_refuses_and_restores`
  or `generated_entry_capsule_outer_carried`; both stayed green. So
  whether dropping a pending `Construct` on an executed edge is lawful
  is unproven on main. This WP owns that question, with Research's
  op-logging non-morphism witness `evt_4ws34d8ghzbmm` (routed by the
  Architect's A+C disposition `evt_j1fqn1n8jny0`).
- **The refusal site may move.** If A+C lands under that disposition's
  branch G, C's classifier and refusal are reverted and the px10 rows
  refuse at the downstream backedge-consumer site. Re-anchor at release.

## Acceptance

- **AC-0 (D0, Architect, before code).** Rule the callable target: where
  the entry continuation is recorded, the call and return ABI of the
  recursor, and how a returning call composes with the active frame.
- **AC-1.** The ten px10 tests in the rescope list pass as they did
  before C (14/14), and P2 and P9 native-build and print 12, byte-equal
  to `ken run` in stdout, stderr and status.
- **AC-2 (Research's witness).** The argv_pipe drain shape with an
  op-logging fold that is not a monad morphism between the recursion and
  the driver. Native output equals `ken run`, and the full op log
  survives.
- **AC-3.** Reverting the returning call puts the AC-1 rows back to C's
  refusal at `core.rs:16322` with no artifact, and the AC-2 row does not
  pass. Restore byte-identically.
- **AC-4.** All 16 LIFTED-IH probes are at parity; touched package
  targets pass by name; Full CI is green on the exact candidate.

## Stop conditions

- The design needs a kernel, surface or durable-format change.
- A row passes only by jumping to the loop. Return to the Architect.
