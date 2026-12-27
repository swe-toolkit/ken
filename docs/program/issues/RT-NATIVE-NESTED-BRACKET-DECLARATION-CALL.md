---
id: RT-NATIVE-NESTED-BRACKET-DECLARATION-CALL
title: "native-build refuses a bracket inside a bracket when the inner body answers with an ordinary recursive function's result, and calls it a compiler bug (N0003)"
status: closed
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS]
blocks: []
github: null
origin: "Adversary evt_4b6nq4h47x2rx on aa6c3ec65; older than that landing. Reproduced by the Steward 2026-12-24. L1b. Steward-framed 2026-12-24."
---

# A nested bracket may answer with a call's result

**Closed 2026-12-27 without a change of its own.** The compiler at `5fb93405b`
builds `a`, `file`, `write_first` and `c`, and each equals `ken run`. An earlier
package removed the refusal. `RT-NATIVE-ARM-BRACKET-THEN-MORE-WORK` carries a row
for `file.ken`.

## Objective

A checked program that opens one resource inside another, and whose inner body
answers with the result of a recursive function, builds natively and equals
`ken run`. Counting the bytes of a buffer inside an open file is such a
program.

## Fixed inputs

Programs: `/workspaces/ken/tmp/adversary-scratch/nested-bracket-call-answer/`.

| Program | Inner body | Native |
|---|---|---|
| `a.ken` | `host_pure` of `count n`, a recursive `Nat → Int` | refused |
| `file.ken` | the same shape, a buffer inside an open file | refused |
| `write_first.ken` | a write, then the call | refused |
| `b.ken` | `host_pure` of a literal | builds, equal |
| `c.ken` | the call behind a run-time choice | builds, equal |
| `one_bracket.ken` | the call, in a single bracket | builds, equal |

- **The refusal:** `N0003`, "DeclarationRef has no planner-derived declaration
  call target", from `validate_declaration_unit_call`
  (`crates/ken-runtime/src/cranelift_backend/lowering/calls.rs`), reached from
  `stage_continuation_context_bodies` (`lowering/units.rs`).
- **Likely cause, from reading:** the generated context body declares the static
  bodies that its retained closures reach
  (`declare_retained_body_targets_in_func`), but not the declarations that they
  call. This is not proved.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch.

## Order of work

1. **AC-0.** Show the cause on `a.ken`, and say why `c.ken` builds. Send the
   Architect the repair before you build it out.
2. Build what the Architect rules.

## Acceptance

- **AC-1.** `a`, `file` and `write_first` build and equal `ken run`, in output
  and exit code. The three controls still do.
- **AC-2.** The lookup stays closed: a call that no retained closure reaches is
  still refused, shown by a unit row.
- **AC-3.** Taking the repair out reddens AC-1's rows. CI is green.

## Stop

The repair would let the lowering resolve a call by name instead of from the
planner's claims.

Checks: 7 fired: `a.ken` and `file.ken` were refused and `b.ken` and `c.ken`
built here, on a compiler older than `aa6c3ec65`. 3 fired: no landed frame names
this refusal.
