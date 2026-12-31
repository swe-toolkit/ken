---
id: LANG-RECURSIVE-RESULT-FOR-A-FUNCTION-FIELD
title: "A function cannot recurse into an action: recursive result for a field that is a function is refused, though the kernel supplies it"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-31: \"yes, schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence.\" Steward-framed the same day. L1b."
---

# Recursion through a field that is a function

## Objective

`match tree { ITree.Vis op next ↦ handle op (recursive result for next) }`
elaborates, where `next` is a function from an answer to a tree. The recursive
result is a function from the answer to the result. So a program can give an
action a meaning, and a proof can speak about it.

## Fixed inputs

- **Refused today,** both in `/workspaces/ken/tmp/stw-proc-proof.xT2F/`, with
  the compiler of UNION-78: `sr2.ken` (`recursive result for next`) with E0016,
  out of scope; `direct_recursion.ken` (`printed (next answer)` under a `λ`)
  with K0014, not terminating.
- **The same proof with a bound on the steps checks:** `p.Proved.ken`;
  `bad.Proved.ken`, whose program prints each text twice, is refused.
- **The specification has it already:** 34, the clause on `recursive result for
  u`, takes an arbitrary branch binding with a validated association. The
  eliminator of `ITree` hands over such a result (36 §2.1); `run_state` in the
  prelude is built on it.
- **The refusal** comes from `infer_recursive_result` in `elab.rs`, when the
  binding has no selected result.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The type of the selected result for a
  function field, also one with more than one argument and one whose argument
  type depends on an earlier field, as the answer of `next` does on `op`. No
  change to the kernel.
- **AC-1.** `sr2.ken` checks, and `sr2bad.ken` is refused at the step of the
  proof.
- **AC-2.** `induction hypothesis for` works for such a field in a theorem about
  every tree, with one row.
- **AC-3.** A field that is a function to another type has no recursive result
  and keeps E0016. A swapped or foreign binding stays refused.
- **AC-4.** One small program with such a function builds natively and equals
  `ken run`, or its refusal is quoted in the handoff.
- **Mutation.** Without the new association AC-1 is red. CI is green.

## Stop

- The kernel would have to accept something that it refuses today.

Checks: 4 fired: the refused and the accepted form were both run. 8 fired: the
control `bad.Proved.ken` differs by one word in the program and is refused.
