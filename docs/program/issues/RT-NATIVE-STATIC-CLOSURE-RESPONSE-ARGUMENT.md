---
id: RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT
title: "A static response argument whose free variable is a static closure value is refused by name under a closure-argument root. Make it build: substitute the static slot with its argument's run words in the response walk"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_3hd1fep6a14a5 on the AGG slice 3 6th stop (evt_6c9rjdz8kks7z), measurement evt_9fwxsetrcm0a, Research advisory evt_3ha8kce06fwn0, thr_2ssqya3p7qc67. Steward-framed, 2026-12-11."
---

# Static closure values in response arguments

## Objective

`line_service` and `supervisor` build past the
`responses.static_closure_response_arguments` refusal that AGG slice 3
lands, and run natively.

## Settled inputs

- **The refusal.** AGG slice 3 item R2 refuses by name when
  `static_response_argument_environment` (responses.rs ~2608) misses a W
  frame input and the source coordinate is a static slot of a
  closure-argument specialization (`static_slot_specialization`). Measured
  population on 842e00a56: line_service 11 demands (static formal
  `P41@6`, Vis 4024, run lengths 8 to 25), supervisor 9 (static capture
  slot `P38@21`, Vis 3276).
- **The design (Architect, from Research).** Re-derive by substitution,
  not translation. Under a CA root, the response walk's entry environment
  substitutes each static slot with its argument's run words, once and
  totally, as Lean's `mkSpecDecl` does at specialization. A response
  argument binds the n run words to W's frame inputs through `run_source`.
  Lowering builds the closure value from those words in the
  `lower_spliced_closure_captures` splice order (core.rs ~14219).
- **Base.** The refusal and its family land with AGG slice 3, routed at
  exact `2d2e50140` (`dec_2cy29ybrcz1ca`). Build on that tip; rebase onto
  main once it lands, before QA.

## Acceptance

- **AC-0 (Architect).** Rule the substitution site and the supervisor
  case, where the static slot belongs to a sibling specialization (CA103)
  and not to the K's W (CA102).
- **AC-1.** Both sentinels move past the named refusal. The family's
  population is 0 on both, and each reaches its next wall or runs and
  matches the reference result.
- **AC-2.** Closed check: no `EntryAbi` coordinate of a static slot
  reaches a binding under a CA root. Mutation: skip the substitution; the
  check and both sentinel rows go red, and restoring turns them green.
- **AC-2b (carried from AGGREGATE-FAMILY AC-1b and Stop A item 7,
  Architect `evt_4pndc84qvrje8` Q2).** Once the sentinels pass phase A:
  selecting the first geometric hit instead of the on-chain one reddens a
  named row, family `CheckedIhEnvironmentTransports`; and both sentinels
  go red under the literal-list `closure_capture_words` and seat-alone
  checked-IH key mutations. Restore byte-identically.
- **AC-3.** CI is green.

## Stop conditions

- The substitution changes the response plan of any program with no
  closure-argument root.
- A miss under a CA root that is not a static slot.

Checks: 4 fired: the obligation is written in the vocabulary slice 3
delivers (`static_slot_specialization`, `run_source`,
`closure_capture_words`), named in evt_3hd1fep6a14a5. 6 fired: the
population is the measured 11 and 9 demands, not inferred.
