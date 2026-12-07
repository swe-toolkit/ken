---
id: RT-NATIVE-BUILD-THAW-FIXTURE-COST
title: "ken native-build of the 245-line buffer_thaw.ken fixture spends about 210 CPU seconds in the elaboration worker. Its test's 360 s deadlock watchdog wraps the build, so the build exceeds it on loaded CI runners and reds unrelated candidates (runs 47313253497, 47321464877). Cut the native-build cost of that program to a small fraction of the watchdog, without changing the watchdog or the rows"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Measured 2026-12-04: two unrelated candidates (FOLDED f6589f99a, CERTIFY 5d518af2f) went red in CI on the same THAW row at the native-build watchdog; locally the row passes 6/6 on main and on both compositions at about 214 s, about 98% native-build CPU (Language evt_2p8swfa4eewaa, Runtime evt_11d3914sgqv0v). Every full CI run is exposed. Steward-filed per COORDINATION section 2."
---

# Native-build of the thaw fixture is cheap

## Objective

`ken native-build crates/ken-cli/tests/fixtures/buffer_thaw.ken` finishes
in a small fraction of the 360 s watchdog on a developer host, so CI
runners keep a wide margin. The rows' outcomes and the watchdog do not
change.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- **The row.** `thaw_ranges_and_resource_outcomes_match_in_both_lanes`
  (`crates/ken-cli/tests/linux_abi_buffer_thaw_stream_release.rs:238`)
  calls `build_artifact`, whose `native_build` runs under `timed`
  (`:30`, `timeout --kill-after=5s 360s`, commented as a deadlock
  watchdog, not a timing assertion). CI's exit 124 came from that build
  (`assert_success` at `:65`).
- **The cost.** On main, six runs gave active test time 212.9 to
  219.4 s. The native-build process's worker `ken-elaboration` was
  runnable throughout and accumulated 209 to 215 CPU seconds; the
  emitted program ran for about one second. CERTIFY composed: 214.95 s.
  Evidence: `/workspaces/ken/tmp/thaw-timeout-ab.70PN8S/` (`results.tsv`,
  `phases.tsv`, `*.proc.jsonl`). The build was not subdivided into
  phases.
- **Siblings.** The same file's other rows native-build `buffer_thaw_only`,
  `buffer_thaw_send`, `stream_early_close` and `stream_repeat_close`
  under the same watchdog.
- **Second witness (P-copy).** `buffered_copy_reaches_pending_alternative_refusal`
  (`crates/ken-cli/tests/rt_native_dynamic_match_nonscalar_arms.rs:103`)
  native-builds `P-copy.ken` under the same 360 s watchdog. It timed out
  at 360.05 s in runs 47737973039 and 47743256381 and takes about 262 s
  isolated on a developer host. `CI-PCOPY-ROW-THREAD-BUDGET` gave it the
  full test-thread budget in `.config/nextest.toml` as a stopgap.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The native-build pipeline's cost on this program (elaboration, checked
core, erasure, planning or codegen, wherever AC-0 finds it), with
timing rows. Remove the `CI-PCOPY-ROW-THREAD-BUDGET` override in
`.config/nextest.toml` once P-copy meets the target. No change to the
watchdog, the fixtures, the rows' assertions, or any program's native or
interpreted output.

The AC-0 ruling (evt_bs9qy8ft87xm) sets two increments, each its own
candidate and each cost-only on its own:

- **Increment A (kernel and driver).** A kernel child adds
  `normalize_folding` to `ken-kernel` with pins k1 to k5, and `normalize`
  stays unchanged. A driver child switches the driver's executable-body
  call to it, with the fold-set pin. Verify assembles. Built with
  Increment B as `9d98229e5`; Kernel QA approved. Verify QA and the
  Architect review.
- **Increment B (planner).** The pass-scoped candidate-row cells in the
  static transition planner. Verify QA and the Architect review.

Regression evidence is the touched targets by name and Full CI. No corpus
or identity census (operator, 2026-12-07).

The 100 s target is measured on whichever increment lands second, with
both in place.

## Acceptance

- **AC-0 (Architect, measured).** A phase profile of the thaw native
  build on main naming where the CPU goes, the repair, and the target
  build time. It sweeps the repair's other consumers.
- **AC-1.** On the candidate, the thaw row's native build meets AC-0's
  target on a developer host, measured over at least three runs with
  base runs in the same session, and so does P-copy's. The five rows in
  the file and the P-copy row pass by name.
- **AC-2.** A mutation that reverts the repair restores the base cost;
  restore it byte-identically.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The repair changes any program's native or interpreted output, a
  kernel verdict, or an admission or classification outcome. The bytes
  and hashes of the native pipeline's derived normalized host package may
  change; the program's own checked package may not.
- The only available repair is raising the watchdog or moving the build
  out from under it; that decision returns to the Steward.

Checks: 4 fired. The watchdog wraps `native_build` (`:52-62`), and the
failing assertion is `build_artifact`'s `assert_success` (`:65`), read on
`ff6f0a4ba`. 8 fired. Base and both compositions take the same time
locally, so a candidate-only cause would show as a difference; none did.

## Adopted rulings (binding over the text above)

- **AC-1 thaw-row bound relaxed** (Steward, section 4c): the thaw row
  native-builds in about 105 s or less, with base measured in the same
  session. The objective is a small fraction of the 360 s watchdog; QA
  measured 101.3 to 104.8 s against base 215 to 245 s. The rest of AC-1
  stands.
- **Struck.** Removing the CI-PCOPY-ROW-THREAD-BUDGET nextest override is
  not in this WP and is not carried as follow-on work.
