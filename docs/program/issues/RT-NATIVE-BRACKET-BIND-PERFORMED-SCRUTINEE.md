---
id: RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE
title: "Inside a bracket body, a value-route bind whose scrutinee is a performing call refuses native at R4 (the supervisor's main, run_actions formal 7), and a trial host-route lowering of that scrutinee passes erasure but fails the static transition planner with N0003. Lower a performed call in a bind scrutinee within a bracket body, in erasure and the planner, so the supervisor's main skeleton builds with exec = run"
status: active
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect SCRUTINEE-DIRECT AC-0 (evt_6w9gnyqnfm4x4) sections 4 and 6: the supervisor needs rule 2 plus Runtime planner support as well as RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY. Framed early, ahead of SELF-RECURSIVE's landing, so both AC-0s can be ruled together (operator 2026-12-04 asked for the exit ETA). Steward-filed per COORDINATION section 2."
---

# A performed call in a bracket-body bind scrutinee

## Objective

The supervisor's main skeleton (`claim { set { register; match { Err ->
passed; Ok -> run_actions .. } } }`) builds natively, and its reductions
v4, v5 and v6 run with exec = run. With SELF-RECURSIVE also landed,
`examples/supervisor/supervisor.ken` has no first error from this
producer.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **Rule 2 as a D0.** At a value-route bind under the carried spine,
  when `performed_bind_call` does not apply, the D0 trial-lowers the
  scrutinee on the host route and emits `Let(host scrutinee, value Ret
  branch)`. It passes erasure, then fails the planner:
  - v6_register: N0003 "a checked-IH slot store has no original
    specialization schema";
  - v5_onecall and v4_matchbody: N0003 "bracket rows are not resolved
    before synthesized seat ownership".
  D0 and fixtures:
  `.scratch/architect-rulings/scrutinee-direct-d0/erasure-d0-final.diff`
  (gate `ARCH_SC2`), v4-v6 beside it. The Architect judged rule 2 as
  drafted "not the shape to ship": its trials hit
  `checked_bracket_marker_wrong_route` on inner release-bind scrutinees.
- **The planner.** `cranelift_backend/planning/static_transition/`
  (`brackets.rs` settles a bracket release as a returned, marked data
  Vis).
- **Next producer.** Under rule 1 plus rule 2 the supervisor stops at
  E0079 `performed_call_scrutinee_not_direct` at `run_actions`, which
  RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY owns.

- **AC-0 ruled (Architect `evt_5dtt1eb9f8wqy`, adopted
  `evt_7kmcs4tw3yazt`).** Builds atop BRACKET-RELEASE `bb7e27f79`; AC-1
  pins per the ruling's section 7. D1 (`evt_7g4vxdv1c7g48`, adopted
  `evt_6e5g3kh8f4bp3`): the v5 True leaf lowers as a pure data leaf. D2
  (`evt_6h7h8h65s2sw`): the v6 no-schema refusal is a population mismatch
  in the recursive-residual planner; the classifier stays. D3
  (`evt_2kn85dfabp9n5`): in-frame context population closure; the
  generated-context population adds units whose selected case body stores
  their own checked IH, appended after call-derived contexts so existing
  ids do not move. Inert on main's building population; the
  non-bracket twins (`nested-console-pure-tail`) are its inertness pins.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Erasure and static transition planner lowering for this shape, with
rows. No kernel, surface, spec, catalog or example change.

## Acceptance

- **AC-0 (D0, Architect, on the SCRUTINEE-DIRECT landed base).** Rule
  the erasure shape (rule 2 or its replacement), the planner change for
  both N0003 causes, which shapes keep refusing, and how this composes
  with SELF-RECURSIVE's lowering. Rule both AC-0s together where they
  touch the same bracket-body path.
- **AC-1.** v4, v5 and v6 build with exec = run. A mutation that reverts
  the planner change returns each to its N0003; restore it
  byte-identically.
- **AC-2.** The px10 rows SCRUTINEE-DIRECT keeps refusing still refuse
  with their current reason, by name. No identity sweep (operator,
  2026-12-07).
- **AC-3.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Residuals

- Static-Vis disjunct in PerformedScrutinee::direct deleted as unreachable:
  elaboration reduces a bind over a literal non-bracket Vis before erasure, and
  bracket_head refuses bracket nodes before direct() at the rule-2 site; route
  lines over the 33 named rows' fixtures were byte-identical before and after the
  deletion. GAP, not measured: a bracket op sitting in a ret-branch or arm body
  that direct() walks into but bracket_head does not; no fixture with that shape
  was found.

## Stop conditions

- The design needs a kernel or surface change, a runtime representation
  change, or a durable closure lane across a Vis suspension.
- AC-0 measures the supervisor stopping at a producer other than
  SELF-RECURSIVE's.

## Adopted rulings (binding over the text above)

- **Scope as revised by the Architect.** D0 classification, D1
  JoinedProducerResult, the parity rows and the revised m1 and m2 pins.
  D3 and D4 are dropped.

## Symptom inventory

Append one line per hard stop; never rewrite history. Architect, stop 3
(evt_6y6g5k6e9rdw6): the three entries are independent. Entries 1 and 2
are the planner's context-population question, closed structurally by D4;
entry 3 is the erasure route classifier.

1. v6 N0003 at `aggregates.rs:5795`: a unit that stores its own checked
   IH has no generated context. Keyed on which units own a call.
2. D3's store-only context, minted in the causal stage, collided with
   response phase A rows. Keyed on the producer stage of the context
   plane.
3. D0 case (b) routes a data Match with no performing leaf as a performed
   scrutinee. Keyed on the arms' syntactic form rather than on whether a
   performing leaf is present.
