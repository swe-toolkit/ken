---
id: PX12-NATIVE-READINESS-PARITY
title: "Spec 38 §1.16.4 keeps the four original readiness operations RepresentedUnavailable, so a native build of any program that opens a readiness set fails with N0001 while the same program runs on the interpreter. Lower ReadinessOpen, ReadinessRegister, ReadinessDeregister and ReadinessWait natively, so a level-triggered readiness program built natively waits, reports and expires exactly as the interpreter does"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [PX12-READINESS-WAIT]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed). Spec 38 §1.16.4 names PX12-NATIVE-READINESS-PARITY as the successor that adds native lowering of the original four readiness operations after Inc B of readiness wait; lanes keep native parity on L1. Operator 2026-10-30: \"Order the linux ABI campaign as you see fit.\" Steward-filed per COORDINATION section 2."
---

# Readiness sets run natively

## Objective

A natively built program that opens a readiness set, registers held
members with `LevelTriggered` interest, waits with a deadline and
deregisters builds, runs, and reports exactly what the interpreter
reports: the same events in the same order, the same `ReadinessExpired`
at the deadline, and the same `ResourceError` for each refusal.
`ReadinessOpen`, `ReadinessRegister`, `ReadinessDeregister` and
`ReadinessWait` become `NativeTested`.

## Settled inputs (main `7274dfe4a`; anchors re-checked at release)

- **The refusal today.** Spec 38 §1.16.4 (`38-ffi-io.md:2839`) makes the
  readiness operations nonambient and `RepresentedUnavailable`, absent
  from `CRANELIFT_HOST_EFFECT_CONSUMERS_V1`, refused by
  `represented_unavailable_lane`
  (`planning/static_transition/effects.rs:481`) with `N0001`, FSOp codes
  2305-2309. Its closing paragraph (`:2907`) names this node.
- **The host operations exist.** `HostOpV1::ReadinessOpen = 0x0901`
  through `ReadinessWait = 0x0904` (`ken-host/src/effect_v1.rs:118-121`);
  the ABI catalog rows are `unavailable`
  (`crates/ken-host/effect_abi_v1.catalog:146-149`);
  `ResourceKindV1::ReadinessSet` has wire code 10 (`effect_wire.rs:583`,
  `abi_v1.rs:1733`).
- **The refusal row.** `px12_readiness_wait.rs:507`
  (`readiness_programs_refuse_native_by_typed_cause_but_streams_still_run`)
  is a transition sentinel over the `PAIRS`, `EXPIRY`, `CHILD` and `MODES`
  fixtures that says it retires with this node.
- **The pattern.** PX11 datagram Inc B (`885723be5`) and
  PX11-NATIVE-RESOLVER-PARITY made represented-unavailable operations
  NativeTested across the ABI catalog, `abi_v1.rs`, `effect_v1.rs`,
  `lowering/effects.rs`, `planning/static_transition/`,
  `native_process_entrypoint.rs` and `ken-verify/src/catalog.rs`. Any new
  response constructor role goes in `POST_IO_ERROR_ROLES`
  (`semantic_ir.rs:911`; Architect `evt_hfp60empegv8`).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering of the four original operations, the set's native
release obligation, the `ReadinessOutcome` reply layout, paired rows, and
the §1.16.4 and §1.16 status turns. `EdgeTriggered` and `OneShot`
registration report their first readiness natively. `ReadinessRearm` and
the nonblocking socket operations, and so rearm and nonblocking drain,
stay interpreter-only; a native build that uses them still refuses by
typed cause. The members admitted are those whose own operations are already
native; AC-0 lists them. No new operation, interest, mode, `IOError`
constructor or wire code.

## Acceptance

- **AC-0 (D0, then Architect, before code).** On the landed base, rule:
  - the native set handle and its release at bracket exit, including on
    the body's error path;
  - the reply layout for `ReadinessOutcome` (a head event and a list of
    further events, or expiry), and any new response constructor role and
    its interning position;
  - which member kinds are admitted natively in this node, and whether
    the child kind and its known-exit sweep need a split increment;
  - the consumer census: native host-effect roster, ABI catalog, executor
    roster, the sentinel's retirement, and every count-bearing sentence;
  - the §1.16.4 and §1.16 status text.
- **AC-1, parity.** Each row runs on both lanes and agrees on exit and
  stdout: the `PAIRS` and `EXPIRY` fixtures and, if AC-0 admits children,
  `CHILD`. A wait whose deadline passes with no ready member returns
  `ReadinessExpired` not before the deadline; a deregistered tag is not
  reported; a registration on a released member refuses with the
  interpreter's `ResourceError`. `MODES` still refuses natively, now
  naming only the rearm or nonblocking codes.
  The EXPIRY native exec row moves to RT-NATIVE-RELAY-IH-RESUME-ENTRY
  (Architect `evt_709pma26zmktm`): its relay resume needs a callable
  post-K entry. This node lands without it, and no row pins its -1.
- **AC-2, mutation.** Make the native wait return the first registered
  tag instead of the ready one: a row with two members where only the
  second is ready reddens on the native lane only, and the expiry row does
  not. Restore byte-identically.
- **AC-3.** Each touched test target passes on the exact candidate by
  name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The native lane needs a kernel rule, trusted postulate or new host
  facility.
- The design changes an existing readiness operation's type, request
  record, wire code or error.
- A row depends on wall-clock timing finer than the deadline contract
  promises.

CI note: a native-build row costs one cold build per test process on CI.
Share one build across rows of the same fixture inside one test (the
`run_cases` pattern) rather than adding a build per row.

Checks: 4 fired. I read §1.16.4's refusal and successor text, the ABI
catalog rows and the transition sentinel on `7274dfe4a`. 6 fired. Child
membership and the known-exit sweep are not assumed to carry over; AC-0
rules them. 8 fired. The first-registered-tag mutant answers the
two-member row wrongly and the expiry row rightly, so it separates a
native wait that reads readiness from one that answers by registration
order.

## Hard-stop inventory (§1b)

1. A bracket body mixing host-operation families and a carried readiness
   reply. The one-leaf relay guard, the specialized-only deadline seat,
   the Specialized-only response-shape gate, the missing response endpoint
   and the unadmitted MonotonicNow owner each had to be widened. Keyed on
   host-op family and response phase (Architect evt_42yd6556hf261).
