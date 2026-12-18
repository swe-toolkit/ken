---
id: RT-PARITY-FIXTURE-RUNTIME-SOURCED-OPERAND
title: "Five rt_parity_native rows reach their governed paths only because closed sub_int operands are opaque to the compiler. Re-source those operands from the runtime so the rows stay load-bearing when the kernel normalizes closed Int arithmetic"
status: ready
owner: language
size: M
tier: T2
gate: architect
depends_on: []
blocks: [KERNEL-UINT8-INT-LITERAL-COMPUTATION]
github: null
origin: "Architect ruling evt_6wek0r8bkk0yt (thr_6c3jktrqg2mbt) on the KERNEL-UINT8 309c2e653 CI red, option (a). Child landing ahead of UINT8 so the candidate keeps kernel and elaborator scope. Runtime-owned fixtures; L1b language ring builds it (operator 2026-11-27). Steward-framed 2026-12-18."
---

# Runtime-sourced operands for five parity rows

## Objective

The five `crates/ken-cli/tests/rt_parity_native.rs` rows that went red on
KERNEL-UINT8 `309c2e653` reach their governed paths through operands whose
kernel normal form is not a closed literal. With the repair, the rows pass
on base and on the candidate. Their assertion bodies and expected counts
stay unchanged.

The rows:

- `composed_return_forward_ret_authority_read_removal_stripe_1`
- `composed_return_forward_ret_proof_consumption_partition_is_exact`
- `checked_ih_fresh_result_capture_population`
- `checked_ih_generated_entry_admission_population_is_total`
- `d1_route_control_misroute_direct_read`

## Fixed inputs

- **Ruling.** Architect `evt_6wek0r8bkk0yt` governs this WP: steps 1 to 4,
  the rejected options (b) and (c), and the candidate fold sites. Follow it
  and do not restate it.
- **Base.** `origin/main` at release. The UINT8 candidate tip is `309c2e653`,
  and the pre-UINT8 comparison base is `4a015087a`. CI run `50334679292`
  holds the failure text.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

Fixture changes only, under `crates/ken-cli/tests/` and their `.ken`
sources:

- no planner, kernel, elaborator or catalog change;
- no new primitive;
- no change to any assertion.

The first step is the ruling's trace, which names the fold for each row as
file:line. Put the trace in the handoff, not in the repo.

## Acceptance

- **AC-1.** The ruling's step-2 measurement: `ken_kernel::normalize` leaves
  the chosen runtime-sourced operand non-literal at `309c2e653`.
- **AC-2.** All five rows are green, with assertions byte-identical, both
  on base and with the repair cherry-picked onto `309c2e653`. Use one named
  `rt_parity_native` invocation per tree.
- **AC-3.** The ruling's step-4 interpreter-versus-native differential
  passes for the repaired fixtures at `309c2e653`. CI is green.

## Stop conditions

- The landed surface has no runtime source whose normal form stays
  non-literal: hard-stop to the Architect with the measurement.
- The step-4 differential differs: that is a soundness defect, and goes to
  the Architect.
- A row cannot reach its path without changing an assertion.
