---
id: RT-NATIVE-HOSTIO-ARGUMENT-TO-RECURSIVE-MEMBER
title: "NONROOT lowers a HostIO answer that calls an admitted recursive member to a direct call, but lower_emitted_member_call lowers every argument as a pure value, so a HostIO computation passed as an argument (rep n (walk k)) is not performed as a computation: the native build writes part of the output, drops an effect and traps with malformed borrowed process input, where the interpreter exits 3 with every effect. Lower a HostIO-typed argument to an admitted member so the native run performs exactly the interpreter's effects, or refuse the shape at build time by a typed cause"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NONROOT-HOSTIO-EFFECT-ANSWER]
blocks: []
github: null
origin: "Adversary finding evt_7cfjn4t75n38p on RT-NATIVE-NONROOT-HOSTIO-EFFECT-ANSWER (0c933914e): the target header claims a full-arity HostIO-answer call to an admitted recursive member never traps with an effect dropped, and a HostIO-valued argument violates it. Not a regression: main's parent behaves the same. L1 Linux ABI program, native parity. Steward-filed per COORDINATION section 2."
---

# A HostIO argument to a recursive member runs natively as interpreted

## Objective

A native program whose HostIO answer calls an admitted recursive member
with a HostIO computation as an argument performs the same effects, in the
same order, and exits with the same status as the interpreter. If a shape
cannot be lowered, the native build refuses it by a typed cause and leaves
no artifact. A run-time trap with an effect dropped is never the outcome.

## Settled inputs (main `0c933914e`; anchors re-checked at release)

- **The route.** `lower_checked_host_computation` tries
  `lower_emitted_member_call` (`crates/ken-elaborator/src/erasure.rs:447`)
  first for an admitted recursive member (`:4442`). The helper lowers each
  non-erased argument through `lower_body_term_with_plans` at path
  `[11, index]` (`:487`-`:510`) and emits a direct `Call`.
- **The reproducer (Adversary `evt_7cfjn4t75n38p`).** `walk` is the e0
  walk: it writes "w" at `Zero` and recurses at `Suc`. `rep` takes
  `act : HostIO AFull ExitCode`, answers `act` at `Zero`, and at `Suc m`
  writes "r" and binds to `rep m act`. Under the NONROOT harness (argv0
  `abcd` on both lanes):
  - `rep (Suc Zero) (walk (Suc Zero))`: interpreter exit 3, stdout "rw";
    native exit 1, stdout "w", then the malformed-process-input trap;
  - `rep Zero (walk Zero)`: interpreter 3/"w"; native exit 1, empty
    stdout, the same trap;
  - `rep Zero (walk (Suc Zero))`: both lanes 3/"w".
- **Not a regression.** With the parent's `erasure.rs` (`46c1a6471`), all
  three rows behave the same, so the gap is in the population NONROOT
  newly claims.
- **The claim that is false.** The module header of
  `crates/ken-cli/tests/rt_native_nonroot_hostio_effect_answer.rs`. None
  of its 30 programs passes a HostIO value as an argument.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The lowering of a HostIO-typed argument on the admitted-member call route,
and the NONROOT target's rows and header. No interpreter, kernel, runtime
ABI or spec change.

## Acceptance

- **AC-0 (Architect, before code).** Rule whether the argument lowers as a
  performed computation (a thunk or deferred emission the callee runs at
  each use) or the shape refuses at build time. Name every other argument
  position of `lower_emitted_member_call`'s four callers that can carry a
  HostIO value, and whether each is in scope.
- **AC-1.** The three reproducer rows are added to the NONROOT target. Each
  either agrees with the interpreter on exit status and stdout, or refuses
  at native build by the ruled typed cause with no artifact. Every existing
  row stays green.
- **AC-2 (mutation).** Revert the repair. The two divergent rows redden and
  `rep Zero (walk (Suc Zero))` stays green. Restore byte-identically.
- **AC-3.** Every touched test target passes on the exact candidate with
  no name filter, and QA re-runs it there. Full-workspace CI is green on
  the exact candidate.

## Stop conditions

- The repair needs a durable native closure lane, a kernel change or trust
  growth.
- A row needs a change to the interpreter's behaviour.

Checks: 4 fired. I read the helper's argument loop and the admitted-member
branch on `0c933914e`; arguments lower as values with no HostIO case.
8 fired. The `rep Zero (walk (Suc Zero))` row agrees on both lanes today,
so AC-2 separates a repair from a change that only moves the trap.

## Symptom inventory

1. The performing-argument predicate skipped closure bodies, but pure
   lowering emits an admitted member's first unfolding as closures applied
   in place, so the performing call was hidden. Keyed on the argument's
   lowered form (an applied closure, not a call).
2. The applied-closure count was dropped at Project, so a closure selected
   from a record and then applied was not visited. Keyed on the value-flow
   form that carries a closure to its application.
