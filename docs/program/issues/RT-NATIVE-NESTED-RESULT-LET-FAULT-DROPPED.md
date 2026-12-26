---
id: RT-NATIVE-NESTED-RESULT-LET-FAULT-DROPPED
title: "A native program answers where ken run stops: an unread let whose value is a recursive call through a nested field is dropped with its fault"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-NESTED-FIELD-MATCH-RUNS-RECURSION]
blocks: []
github: null
origin: "Adversary evt_7f2hb5amv728d, finding 2; older than 171d7ebe6. Reproduced by the Steward, 2026-12-23. Steward-framed 2026-12-23."
---

# Native keeps the fault of an unread let over a nested recursive call

## Objective

A native program stops with the fault that the source program contains, also
when the faulting value is a recursive call through a nested field.

## Fixed inputs

```ken
Join k b ↦ match b { MkBox p ↦ let q : Int = go p in 7 }
```

`Rose` and `go` are those of `RT-INTERP-NESTED-FIELD-MATCH-RUNS-RECURSION`. The
tree is built at run time and ends in `Tip 0`.

| program | `ken run` | native |
|---|---|---|
| `v_let` | zero divisor | exit 0, answer 7 |

- Spec 42 §2: "unreadness alone is not a reason to drop a computation that can
  raise a fault". The program writes this `let`.
- The Adversary reports the same loss when `go p` is an unread argument or
  constructor field, stands inside `add_int`, or is bound outside the inner
  match. The same `let` over a plain list traps natively, as it should.
- **Cause, by reading:** `go p` becomes the variable of the generated result.
  `Reach::mentions` answers false for a variable
  (`crates/ken-elaborator/src/omega_erasure.rs:636`), so the `let` is
  substituted away (`:943`).
- **Keeping the `let` is not enough.** On a run-time tree, native refuses the
  programs that use the result (E0079,
  `checked_computational_ih_slot_unconsumed`).

Programs: `/workspaces/ken/tmp/nested-result-read/` (`v_*`, `k_*`, `s0_let`,
`x_boxkeep`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** Whether the E0079 refusal is lifted here. A refusal in
  place of a lost fault is an acceptable first landing.
- **AC-1.** No program in the folder answers natively where `ken run` faults,
  and each still answers with divisor 2, or is refused by name.
- **AC-2.** Undoing the repair reddens the `v_let` row and an argument row.

## Stop

The repair keeps work that cannot fault in ordinary programs, and an existing
native row changes.

Checks: 3 fired: `RT-NATIVE-FAULT-ORDER-FUNCTION-RESULT` covers calls that
return functions, and `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` the opposite
fault. 8 fired: with divisor 2 both lanes answer 7.
