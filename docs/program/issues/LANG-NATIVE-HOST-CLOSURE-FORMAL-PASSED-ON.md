---
id: LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON
title: "A function that passes its own function parameter straight on to another I/O function is refused by native-build with E0079, while the same call with an explicit lambda builds"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-FUNCTION-PARAMETER-FORWARDED]
blocks: [APP-KV-SERVICE-RUNS-NATIVELY, LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED]
github: null
origin: "Measured in RT-NATIVE-FUNCTION-PARAMETER-FORWARDED (thr_3cq659a4xs0nj) by the language ring; rerun by the Steward 2026-12-23. L1b. Steward-framed 2026-12-23."
---

# Passing a function parameter on builds natively

## Objective

`inner fuel n next`, where `next` is the caller's own function parameter,
builds natively like `inner fuel n (λm. next m)`.

## Fixed inputs (measured on `ab9bf8aa5` with FUNCTION-PARAMETER-FORWARDED)

- **Programs** in `/workspaces/ken/tmp/cat-native-eta/`, with `probe.sh`:
  `io-inside-bind.ken` and `io-called-and-forwarded.ken` refuse with
  `[host_answer_member_not_performed]`, "`inner` requires a host-lowered
  closure at formal parameter 3". Their `-eta` twins differ only in the
  lambda; they build and equal `ken run`.
- **The site:** in `lower_emitted_member_call`
  (`crates/ken-elaborator/src/erasure.rs`), only a lambda or a partial
  recursive application reaches `lower_host_member_argument`. A variable goes
  the value route and is never certified.
- **Not this:** a named top-level function passed by name builds
  (`direct-bare.ken`), because the checker has already unfolded it.
  `io-thunk.ken` has its own tag, `host_thunk_formal_unadmitted`.

- **Again true** (Steward, 2026-12-30) with the compiler of
  `wp/LANG-NATIVE-CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD`: both programs are
  refused in the same words, both `-eta` twins build and equal `ken run` for 0, 1 and
  2 arguments. Programs and `b.sh NAME...`:
  `/workspaces/ken/tmp/stw-loopfold.1mqK/`.
- **Why now:** this refusal stops `serve_loop` of the native key-value service.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

Certify a variable argument that names the caller's own function parameter
when that parameter was itself certified at the needed arity; otherwise keep
the refusal.

## Acceptance

- **AC-1.** Both programs build natively and equal `ken run`.
- **AC-2.** A parameter whose arity differs from the callee's is still
  refused, in a unit row if no source program reaches it.
- **AC-3.** The handoff says what the key-value service (`fused.ken`, `nb.sh` in
  `/workspaces/ken/tmp/fi-log-ev/`) meets next after this repair: the first refusal
  with its text, or that it builds, or that the build did not finish with the time.
  One run, outside the test files.
- **Mutation.** Removing the new case turns AC-1 red with the text above.

## Stop

- The caller's parameter is not certified on some path that reaches the call.

Checks: 9 fired: the twins differ only in the lambda.
