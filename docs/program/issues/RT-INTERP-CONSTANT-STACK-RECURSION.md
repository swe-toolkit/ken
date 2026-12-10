---
id: RT-INTERP-CONSTANT-STACK-RECURSION
title: "The interpreter spends native stack on every Ken call, tail or not, so any list-recursive catalog function aborts with C0023 once its input reaches a few thousand cells; a 1 MiB reply cannot round-trip through Connection.from_host and to_host on the default worker. Bound interpreter native stack independently of data length"
status: closed
owner: ergo
size: M
tier: T1
gate: architect
depends_on: []
blocks: [APP-SERVICE-WIRE-TO-HOST-STACK]
github: null
origin: "Architect ruling evt_351j5p0c57snb upholding the APP-SERVICE-WIRE-TO-HOST-STACK stop (evt_4kpv812wmmmc2, ergo-leader evt_19nx8bctt8wfq). Measured product defect on the practical client pair (file_service large replies). Steward-framed; Ergo owns it on the RT-INTERP-INTERN-COMPOUND-COST precedent."
---

# Interpreter native stack independent of data length

## Objective

On the default worker stack, a 1 MiB reply round-trips through
`from_host` and `to_host`, and file_service serves a 65,536-octet file
without the process exiting. Native stack in `ken-interp` no longer grows
with the length of the data a structural recursion walks.

## Settled inputs

- **The mechanism.** This was verified at `101b67576` (Architect
  evt_351j5p0c57snb).
  - `Term::App` calls `apply(fv, uv, ..)` (`eval.rs:2926`).
  - The Closure arm of `apply` calls `eval(&env2, &body, ..)`
    (`eval.rs:3136-3142`).
  - There is no loop or trampoline, so every object-level call costs
    native frames, in tail position or not.
  - That is about 32 KiB of debug native stack per reply octet on the
    frame's 256 MiB worker.
- **The population on the reply path** has two shapes:
  - Tail modulo constructor: `from_host` (`Connection.ken.md:220`),
    `length` in `canonical_length_field`, and `length` in `send_wire`.
  - Neither: `to_host` wraps its recursive result in a match on `Option`,
    and `decimal_rev` (`Message.ken.md:273-277`) is
    `succ_decimal (decimal_rev k)`.
- **The separating observation.** Forcing `from_host` alone at 1 MiB
  fails with C0023 (`/workspaces/ken/tmp/ergo-wire-stack.5Rq6Cz/from-host-only.*`).
- **Rejected:** O(log n) doubling walks, per-function catalog rewrites
  as the fix, and a new primitive. The Architect gave three reasons. They
  do not reach constant depth, they leave the class open for the next
  consumer, and they push an evaluator limit into definitions that
  theorems unfold.
- **Catalog source keeps its structural form.** If a mechanism needs
  accumulator forms, each one carries an agreement lemma, so Message's
  content-length theorems still state over the structural definitions.

## AC-0 (Architect, done)

Ruled `evt_33vqtxx764ynb`, relayed in full by ergo-leader
`evt_75rbn8b475qeg`: mechanism **(ii)**, heap continuations as a
defunctionalized CEK loop in `ken-interp`. No catalog change.

- **Measured.** One object-level recursive call is one 9-frame period of
  30,256 debug bytes through `eval_in_erasure_scope`, `eval`, `apply` and
  `elim_reduce`. The recursion is in constructor-argument position, not
  tail position, and `elim_reduce`'s `apply(method, ih)` is non-tail.
- **Second class member.** Dropping a 1 MiB list recurses natively
  through `Ctor` args, independently of evaluation.
- **Obligations.**
  1. Tail positions push no continuation frame. Keep call-by-value
     left-to-right order, `Unknown` strictness, the RTP1 dead
     recursive-argument skip, the erasure scope with its `catch_unwind`,
     and `watched_term`. Public `eval` and `apply` signatures unchanged.
  2. Recursive re-entry into `eval` only on the ruling's bounded
     allowlist (J, `cast_push_params`, `eq_reduce`,
     `checked_type_value`, `result_reply_slots`, the `drive_h` family).
  3. Iterative Drop through a newtype owning `Ctor` args and `Pair`
     contents, not `impl Drop for EvalVal`.
  4. Value walkers (`to_rt`/publish, `values_agree`, `eval_vals_eq`,
     derived `PartialEq` and `Debug`) are iterative or shown bounded on a
     1M-cell list.
  5. Stated-stack pins under `stated-stacks` with `Builder::stack_size`:
     drop a 1M-cell list on a small stated stack; run `from_host` and
     `length` at n and 4n on the same stack; mutation-prove each pin.
- **Native backend.** Same class (no `return_call` or tail call
  convention). Observation only; a residual for the Steward.

## Deliverable

The heap-continuation evaluator loop, iterative Drop, and the stated-stack
pins of obligation 5. No catalog change.

## Acceptance

All rows run on the default worker stack, with `RUST_MIN_STACK` unset.

- **AC-1.** A file_service row serves a 65,536-octet file. The reply is
  byte-equal, and a later request on a second peer is still answered.
- **AC-2.** A pure row converts a 1 MiB wire with `to_host (from_host
  xs)` and gets `Some xs` back.
- **AC-3.** Mutation: reverting the evaluator change turns AC-1 and
  AC-2 red with C0023. Restore afterwards.

## Stop conditions

- If neither mechanism passes AC-2 without a spec change, stop and
  report what was measured.
- If the D0 shows the native backend has the same class, record it as a
  residual for the Steward. Do not fix it here.
