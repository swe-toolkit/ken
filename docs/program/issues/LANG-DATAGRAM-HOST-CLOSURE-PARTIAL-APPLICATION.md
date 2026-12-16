---
id: LANG-DATAGRAM-HOST-CLOSURE-PARTIAL-APPLICATION
title: "Past the List.Cons census, datagram_probe native-build refuses host_answer_member_not_performed at idle_server: idle_events requires a host-lowered closure at formal parameter 5, and the argument is the partial application idle_server more server, not a lambda. Lower the lawful shape or name the source repair"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER]
blocks: []
github: null
origin: "Next boundary reported by LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1 (language-implementer, handoff evt_d1aaawpv2xn4, bc37ee039); Architect-predicted. Steward-framed 2026-12-16 as L1b runway for the datagram exit program."
---

# A partial application passes as a host-lowered closure

## Objective

Make `datagram_probe` native-build get past `idle_server`, then report the
next boundary. This is one of the four exit programs in
`docs/program/10-linux-abi-completion.md` §6.

## Settled inputs (measured on bc37ee039)

- **Measured boundary.** With CENSUS AC-1 applied, the native build stops
  at 52 s of the 360 s watchdog. `idle_server` refuses with
  `host_answer_member_not_performed`, which reads "idle_events requires a
  host-lowered closure at formal parameter 5"
  (`refuse_uncertified_host_argument`, `crates/ken-elaborator/src/erasure.rs`
  near :454).
- **Source shape.** `datagram_probe.ken:879` passes
  `(idle_server more server)` as `next_wait`. The declared type of
  `next_wait` is `Nat → ResponderState → HostIO AFull Body`, so the
  required arity is 2. The argument is a partial application of an
  admitted recursive performing member with two arguments missing. It is
  not a lambda.
- **Why it refuses.** `lower_emitted_member_call` (erasure.rs near :646)
  routes an argument to `lower_host_member_argument` only when the argument
  is a `CheckedCoreBodyTerm::Lambda`. That function certifies only
  `arity` leading `Lambda` binders around a host computation (near :3910).
  Any other argument is lowered as a plain term with `certified = false`
  and refused at :660. The same refusal is also raised at :4120, :4157
  and :5367.

## AC-0 (measure, then Architect rules)

- **Which site.** Name the call site among :660, :4120, :4157 and :5367 that
  fires, and the checked form of the argument there.
- **Normalization.** Say whether an eta-expanded source form,
  `(λn st. idle_server more server n st)`, survives to the checked view
  as two `Lambda` binders, or is eta-reduced back to the partial
  application.
- **Siblings.** Count every argument at a host-closure formal (one that
  `direct_called_formals` or `member_host_arguments` requires) that is not
  a syntactic `Lambda`, in `datagram_probe` and in the other three exit
  programs (`line_service`, `supervisor`, `tree_mirror`). Report the shape
  of each one: a partial application, a bare variable or another form.
- **Ruling.** The Architect chooses one of two repairs. The first lowers
  a saturating partial application of an emitted member as its
  eta-expansion. The second repairs the source and keeps the refusal. Make
  no repair before the ruling.

Use at most two bounded runs with log-only markers, restored byte for
byte. AC-0 may run read-only on the exact CENSUS AC-1 tip before that WP
lands.

## AC-1

- **Gets past idle_server.** `datagram_probe` native-build gets past
  `idle_server` within the 360 s watchdog, and the next boundary is
  reported.
- **The refusal still bites.** If the repair is in lowering, a mutation
  that drops the new arm reproduces the refusal at `idle_server`. A
  partial application that does not supply the required arity is still
  refused, and a test proves it.
- **Controls unchanged.** The other three exit programs keep their current
  first native refusal, and every completing native row keeps
  byte-identical output. Every new test file has its
  `scripts/ci-read-sets.tsv` row.

## Stop conditions

- The checked view eta-reduces the source lambda, and the lowering repair
  needs a new closure kind in the runtime: stop to the Architect.
- After `idle_server`, the next refusal is runtime-owned: report it, and do
  not fix it here.

## Hard-stop inventory

§1a count 0.
