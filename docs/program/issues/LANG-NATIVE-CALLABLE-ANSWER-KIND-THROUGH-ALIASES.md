---
id: LANG-NATIVE-CALLABLE-ANSWER-KIND-THROUGH-ALIASES
title: "Classify a carried recursor's native answer kind by its codomain's meaning, not its spelling, so an alias-spelled Nat or Bool answer native-builds with exec = run instead of trapping"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING]
blocks: []
github: null
origin: "Adversary evt_1krd6tny5w5tf on SCRUTINEE-LOWERING 3791da6b4 (introduced: fail-closed refusal became a native trap). Fills the LOWERING residual 'non-scalar InvocationReturn answers ride the root site' where a measured defect names it. Steward-framed, 2026-12-14."
---

# Callable answer kind: see through aliases

## Objective

A carried recursor whose return type is spelled through a transparent
alias (`const N : Type = Nat`, `fn f (m : M) : N`) and which calls
itself inside a match or if scrutinee native-builds, and its native exit
code equals `ken run`'s. Today it builds and the binary traps with "ken
native trap: entrypoint returned a malformed ExitCode". At `3791da6b4^`
the same program was refused by name.

## Settled inputs (measured at `3791da6b4`)

- **Trigger.** Landed fixture `w1s.ken` with the codomain spelled `N`:
  `ken run` exits 10 with no args and 11 with one; native exits 1 both
  times. The Bool twin (`n19_bool.ken` with `const B : Type = Bool`)
  gives run 11/12, native 1/1. Fixtures are in
  `crates/ken-cli/tests/fixtures/rt_native_carried_recursive_scrutinee/`.
- **Controls that already pass** (exec = run): unaliased `w1s` 10/11;
  aliased `N` with the self-call outside the scrutinee 12/13; aliased
  `f : M -> N = g m` wrapping an unaliased recursor `g`, 10/11.
- **Mechanism.** `record_invocation_return`
  (`crates/ken-elaborator/src/erasure.rs:2499`) takes
  `checked_type_head_symbol` of the codomain, which is the const `N`;
  `answer_kind_for_head` returns None and no answer site is minted. The
  callable then resolves the root's ExitCode site
  (`crates/ken-runtime/src/cranelift_backend/lowering/mod.rs:14978`)
  and its Nat or Bool word is read as an ExitCode.
- **Existing helper.** `checked_pi_codomain_through_aliases`
  (`checked_core.rs:6116`) unfolds bare transparent aliases, never
  `keep`, and fails closed after eight unfoldings.
- `record_match` (`erasure.rs:2570`) takes its head from the same
  lookup. Whether it is exposed is unmeasured.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The answer kind of a non-root callable, and of a match result if
`record_match` is exposed, is chosen from the alias-resolved codomain
head. The implementer probes `record_match` with an aliased result type
first. Out of scope: the pre-existing List-field IH elaborator panic at
`erasure.rs:2878` (same report); it is not touched here.

## Acceptance

- **AC-0 (Architect).** Confirm the repair site and whether the
  root-site fallback needs a fail-closed backstop for a scalar-meaning
  callable that still mints no site.
- **AC-1.** The aliased `w1s` (N) and aliased `n19_bool` (B) rows,
  committed to `rt_native_carried_recursive_scrutinee`, native-build
  with exec = run on both argument counts (10/11 and 11/12).
- **AC-2.** Mutation: restore the spelled-head lookup in
  `record_invocation_return`; both AC-1 rows redden (trap or refusal)
  and restore green. If `record_match` is repaired, its own mutation
  reddens its own row.
- **AC-3.** The existing `rt_native_carried_recursive_scrutinee` rows
  and the three controls keep exec = run. Full CI green on the exact
  candidate.

## Stop conditions

- An alias form the helper does not unfold (applied or opaque) still
  reaches the root ExitCode fallback with a scalar meaning: report it
  to the Architect; do not widen the unfolding.
- The repair needs a change to the root-site fallback in `lowering/`
  beyond what AC-0 rules.

## Residual

Architect `evt_4f9tp0h9e3ejb`, verbatim: "A non-root callable can still
have a scalar runtime meaning and mint no site in two ways: an applied
or opaque alias, measured per section 3; a polymorphic codomain
variable, e.g. `(a : Type) -> ... -> a` instantiated at Nat. In both
cases the answer kind is a property of the instantiation, which neither
the producer nor lowering carries. Closing that is a design WP, not a
backstop in this one."

Measured (verify-implementer `evt_1r3xaq94hr340`): the `Id Nat` probe
runs 10/11 and native traps 1/1, unchanged from base. Carried by
`LANG-NATIVE-CALLABLE-ANSWER-KIND-BY-INSTANTIATION`.
