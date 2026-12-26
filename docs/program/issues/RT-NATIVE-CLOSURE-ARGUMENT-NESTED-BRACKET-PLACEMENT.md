---
id: RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT
title: "A recursive function with a static function parameter cannot build natively when it opens one resource inside another. Place the nested bracket's response, and carry the parameter through it"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY, RT-NATIVE-FUNCTION-PARAMETER-FORWARDED]
blocks: []
github: null
origin: "Architect ruling evt_64mpznwm6h6y6 sections 3 and 5, on the M0 report evt_756qzvs54knzr (thr_3b8ab7e33pk2c). L1b, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-23."
---

# A bracket inside a bracket, under a static function parameter

## Objective

A recursive function that takes a static function parameter and opens a
buffer inside an open file (`withResource` around `withBuffer`) builds
natively and equals `ken run`.

## Settled inputs (measured on `dc7dc701c`)

- **The refusal, verbatim:** "ClosureArgument: an occurrence in
  decl:native-program::stage has a plan owned per declaration, which a
  closure-argument specialization does not own". It is raised in
  `build_k_call_placement_plan`
  (`planning/static_transition/aggregates.rs:7300`).
- **`datagram_probe` stops here.** With `RT-NATIVE-FUNCTION-PARAMETER-FORWARDED`
  it gives the same refusal at `attempt_actions` (`evt_1fax2n2wp0pv2`).
  Whether the rule below repairs it is not measured.
- **With two specializations** (`c5`) it is an internal error: "nested bracket
  instance parent has ambiguous response contexts".
- **Controls that build and match:** the same nest without recursion, and one
  bracket with recursion.
- **Two refusals are reached only past this one:** checked-IH application
  (`lowering/core.rs:10590`) and composed return (`:11308`), each "a
  closure-argument worker's static argument run word". This package assembles
  both. Checked-IH transport (`:11047`) stays refused.
- **Rule to test:** keep the emission-chain match. If there is none, accept
  exactly one destination copy with the same `scope_context()`; otherwise
  refuse as now.
- **Programs:** `/workspaces/ken/tmp/closure-argument-followups/` (`c1`, `c3`,
  `c5`). `/workspaces/ken/tmp/static-run/` holds the other shapes.

## Order of work

1. **AC-0.** Prototype the rule, and report to the Architect what `c1`, `c3`,
   `c5`, `datagram_probe` and `tree_mirror` do with it. The base is
   `steward/base-bracket-placement` `ddceb6042`, both dependencies merged.
2. Implement what the Architect rules.

## Acceptance

- **AC-1.** `c1`, `c3` and `c5` build natively and equal `ken run`, and between
  them reach both assembled sites with a static run word. `datagram_probe`
  builds, or its next first refusal is quoted verbatim.
- **AC-2.** Restoring either refusal turns its row red with its own text.
  Swapping two run words turns a row red. A nest with two copies in one scope
  context, if a program can write one, stays refused.
- **AC-3.** Every new test file has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row.

## Stop conditions

- The single-copy rule picks a wrong destination for any shape: stop to the
  Architect.
- `c5` needs a separate repair: land `c1` and `c3`, and report it.

§1a count 0.

Checks: 4 fired: the rule is untested, so AC-0 runs it first. 9 fired: the
nest without recursion builds, so the block is the specialization and not the
bracket shape.
