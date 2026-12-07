---
id: RT-NATIVE-RECURSIVE-STATIC-CLOSURE-ARGUMENT
title: "A recursive declaration that calls a closure parameter passed unchanged at every recursive call checks and runs, but native-build refuses it with N0001 Call: callee is not a closure, even when the declaration is pure; the non-recursive twin builds. Lower the declaration under the caller's static closure so exec equals run, with no indirect call"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-POLYMORPHIC-INDUCTIVE-TYPE-ARGUMENT]
blocks: [RT-NATIVE-HOSTIO-ANSWER-MEMBER-DIRECT-STYLE]
github: null
origin: "Architect HOSTIO-ANSWER AC-0 evt_vc6pqxk3ey7h §2, MEASURED on c41e9b902: making run_actions direct-style needs this enabler first. Operator: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# Native build of a recursive call through a static closure

## Objective

A recursive declaration that calls a closure parameter builds natively,
and its executable's exit and stdout equal `ken run`'s. The closure must be
passed unchanged at every recursive call (a static argument). This holds
for pure answers and for HostIO answers. The backend gains no indirect
call.

## Settled inputs (POLYMORPHIC candidate `c41e9b902`; re-checked at release)

- **The minimal pair, measured by the Architect.** `c8_pure` is
  `fn go (fuel : Nat) (n : Int) (k : Int → Int) : Int`, with `Zero` giving
  `k n` and `Suc smaller` giving `go smaller n k`, called from `main` with a
  lambda. Native-build refuses with N0001 "Call: callee is not a closure";
  run gives 4. `c9_pure_nonrec`, the same function without recursion,
  builds, and exec 5 equals run 5, because the call site lowers it with `k`
  known. The rows are in `.scratch/arch-hostio-wt/arch-rows/`.
- **The refusal.** `cranelift_backend/lowering/core.rs:18881` and `:18884`
  refuse a `Call` whose callee is a carried runtime word. The backend
  states it has "no `call_indirect`, no runtime selection, no tag or layout
  dispatch" (`core.rs:13514`), and that invariant stays.
- **Consumers of the refusal text.** `rt_native_carried_response_match.rs`
  (`CALLEE_NOT_CLOSURE`, `:147`), `core/tests/specialization_binding.rs:668`
  and `core/tests/source_frame_bridge.rs:5140` name it. AC-0 says which of
  them move.
- **The downstream population.** The supervisor's `run_actions` has four
  lambda sites for its `next` closure: `supervisor.ken` `:346`, `:357`,
  `:394` and `:436`. The two at `:357` and `:394` re-enter
  `supervise_loop`, so the recursion is mutual through `next`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The native lowering change AC-0 rules and the rows below. No kernel,
surface, catalog or host change, and no erasure change for HostIO: the
HostIO recognizer belongs to RT-NATIVE-HOSTIO-ANSWER-MEMBER-DIRECT-STYLE.

## Acceptance

- **AC-0 (D0, Architect, before code).** Rules:
  - the static-argument lowering at the call site, and the code identity
    key (the declaration plus the checked occurrence of the lambda site,
    never capture values);
  - how native plans, keyed by checked occurrence path and consumed once
    per path, admit one body lowered once per site: a specialization
    component in the plan identity, or plans issued per specialization;
  - mutual recursion through the closure, as in `supervise_loop`;
  - the refusal for a closure that is not static (changed at a recursive
    call), and the consumers above.
- **AC-1.** `c8_pure` native exec equals run (4), and its base twin refuses
  at N0001. Add one row with a capturing lambda, one with two lambda sites
  for the same declaration in one program, and one with mutual recursion
  through the closure, each with a base twin that refuses.
- **AC-2.** `c9_pure_nonrec` keeps building with exec 5 equal to run 5.
  A non-static closure argument still refuses by a typed cause. The
  existing native rows that name the refusal pass by name, or move as AC-0
  rules.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- The lowering needs `call_indirect`, runtime selection or tag dispatch.
- Code identity depends on a capture value or a runtime activation.
- The planner cannot issue or key plans per specialization without
  changing a checked term's public shape.
- The change collides with L1's PX12 or RESUME-ENTRY paths in a way that
  one of the two cannot rebase onto.
- Exec and run differ on any row.

Checks: 4 fired. The Architect wrote the obligation (`k n` at a recursive
leaf lowers to a call of the known closure) and measured it refused on
`c41e9b902` in pure form; the frame does not assume the plan design. 3
fired. I grepped the refusal text across `crates/` at `c41e9b902`; three
test sites name it. 8 fired. `c8_pure` refuses on base and `c9` builds, so
the recursion, not HostIO, separates them; each AC-1 row needs a refusing
base twin.
