---
id: APP-KV-SERVICE-RUNS-NATIVELY
title: "kv_service as a native program that starts from a log of 16,000 records in two seconds"
status: active
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-RELEASE-WALKS-ALL-IT-KEEPS, RT-NATIVE-PLANNER-VISITS-EACH-EDGE-ONCE, APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG, LANG-NATIVE-CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD, LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON, LANG-NATIVE-NESTED-FOLD-INSIDE-TWO-BRACKETS, LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM, RT-NATIVE-STACK-OF-A-STATED-SIZE]
blocks: []
github: null
origin: "Split by the Steward 2026-12-29 from APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG after its AC-0, evt_6xsd0rf78wrt9. L3."
---

# The service, compiled

## Objective

`kv_service` builds natively, starts from a log of 16,000 records in less than two
seconds, and keeps the guarantees G1 to G4.

## Fixed inputs (compiler of UNION-50, prototype without proofs)

- **Three packages stand in front:** the two refusals (E0074, then E0079 in
  `serve_loop`) and the stack for long lists. With a way around the first two, a
  service with a trivial reader builds.
- **Every part of recovery is linear natively,** up to 2,000 records; larger logs
  were not reached. `recover` as a whole is not, because of the function that it
  passes on; the package before this one takes that function out.
- **The conversion of a log to octets is not linear** in the prototype: 26 times as
  long for four times the data. The cause is not known.
- **The prototype took 15 minutes to build** with one store.
- Programs: `/workspaces/ken/tmp/fi-log-ev/` (`fused.ken`, `stages.ken`, `nb.sh`).

**Measured 2026-12-30** (AC-0, `evt_3gg3dvm82792a`; programs in
`/workspaces/ken/tmp/fi-kvn-ev/`). The service builds with all refusals repaired, in
535 s of processor time, and answers as `ken run` does, also after a restart.

- **The conversion** slows down in the run-time support, not in the program:
  `RT-NATIVE-LOOP-RELEASE-WALKS-ALL-IT-KEEPS`.
- **The build** loses 180 s in two searches:
  `RT-NATIVE-PLANNER-VISITS-EACH-EDGE-ONCE`. It is lowered twice, and that costs
  another 225 s: `RT-NATIVE-MOST-PROGRAMS-ARE-LOWERED-TWICE`.
- **The start** from 16,000 records takes 8.3 s, and 4.1 s with the first repair.
  Most of the rest is the comparison of keys. A cheaper order takes it to 2.8 s, on a
  busy machine and with 974 MiB.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the conversion spends its time on, traced
  with one change that removes only that. Where the build time goes.
- **AC-1.** The service builds in less than five minutes, and equals `ken run` on the
  landed rows of the service.
- **AC-2.** It starts from 16,000 records in less than two seconds and 1 GiB, with
  the profile that the example ships. From 4,000 to 16,000 records the time grows by
  a factor of five at most.
- **AC-3.** A mutation that takes the cheaper order of keys back turns a named row
  red. The conversion has its row in the package of its own. CI is green.
- **Amended:** what is left here is the order of keys with its proofs, the profile of
  the example, and the rows of AC-1 and AC-2 once the packages in front have landed.
  AC-2 is measured on a quiet machine. If it takes more than two seconds then, the
  handoff says where they go, and the Steward decides.
- **Two candidates** (Steward, 2026-12-31). On main without
  `LANG-NATIVE-NESTED-FOLD-INSIDE-TWO-BRACKETS` the service does not build. The first
  candidate is the cheaper order of keys with its proofs and claims nothing native.
  The second, after that package, has the profile, the native part of the page, and
  AC-1 and AC-2.

## Stop

- A further defect of the compiler stops the build: report it with a small witness;
  it becomes its own package.

Checks: 4 fired: the three packages in front each have a witness that was run. 6
fired: nothing above 2,000 records has run natively.
