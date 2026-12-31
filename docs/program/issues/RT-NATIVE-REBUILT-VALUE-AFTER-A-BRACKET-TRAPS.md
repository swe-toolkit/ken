---
id: RT-NATIVE-REBUILT-VALUE-AFTER-A-BRACKET-TRAPS
title: "A native program builds without a message and traps while it runs: after a call that opens and closes a buffer, a value rebuilt from the fields of a value chosen between two constants"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-LIST-TAIL-OF-TWO-CONSTANTS]
github: null
origin: "adversary evt_5qdxantaqzbq0, the same on the compiler of UNION-43. Measured further and Steward-framed 2026-12-30. L1."
---

# A rebuilt value after a bracket

## Objective

This ordinary program builds natively and answers as `ken run` does:

```ken
match words { Nil ↦ host_pure AFull Int 5; Cons _ _ ↦
  host_bind AFull Hold Int
    (host_bind AFull Int Hold (after_a_buffer x) (λz.
      host_pure AFull Hold
        (match (match leq_int z 0 { True ↦ one; False ↦ two }) {
          MkHold p q ↦ MkHold p False })))
    (λ_. host_pure AFull Int 5) }
```

`after_a_buffer` opens and closes a `withBuffer` and answers `x`; `one` and `two`
are constants of `main`. Today the build says nothing, and the program ends with
"ken native trap: malformed borrowed process input", exit 1. What it did before the
trap stays done.

## Fixed inputs

Run on the compiler of `452c15237` before its last commit. Programs and tool:
`/workspaces/ken/tmp/stw-rebuilt.ts5a/`, `bash one.sh KEN LIB.a NAME n`. The first
eight controls of the finding are in
`/workspaces/ken/tmp/adversary-scratch/value-rebuilt-after-a-buffer-traps/`.

| Change to the program above | Native |
|---|---|
| none (`a`); the next step reads the value (`read`) | traps |
| both fields kept (`field`), an `Int` field (`ints`, `ints_read`) | traps |
| rebuilt under a `let` (`letv`), in a pure function of its own (`fun`) | traps |
| the constants written in the arms (`in_place`) | traps |
| `Option Int` in place of the own type: `Some k ↦ Some Int k` (`option`) | traps |
| the choice made on `words` (`choice_words`), an `Option` around (`opt_around`) | traps |
| one or both values from the run (`one_const`, `from_run`) | right |
| a computed number in the new value (`computed`) | right |
| a number test around in place of `match words` (`num_around`) | right |
| the buffer opened in `go` itself (`inline_buf`) | right |
| a write in place of the buffer (`write_fn`), no step (`b_no_buffer`) | right |
| the choice without a rebuild; the answer given inside the case | right |

- **What they share:** a call to a procedure with a bracket in it, a data match
  around the whole, a choice between constants, and a rebuild from its fields. This
  is read off the table, not traced.
- **Where it ends, from the finding:** `ken_boundary_store_field_local` refuses to
  store the rebuilt value, a cell with tag 9 (`InvocationAggregate`), into the `Ret`
  cell around it, which has tag 5 (`PersistentGround`). The tags are chosen in
  `build_aggregate_ownership_plan`. Why the parent's record misses that owner is not
  known.
- **Not the same as** RT-NATIVE-LIST-TAIL-OF-TWO-CONSTANTS, where the check in
  lowering refuses to build. Here that check says nothing.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** Which plan leaves out the owner, why the
  check in lowering does not see it, and the repair. Say whether the neighbour above
  has the same cause; if one repair closes both, take it in.
- **AC-1.** `a`, `read`, `ints_read`, `fun`, `option`, `choice_words` and
  `opt_around` are rows that equal `ken run` for no word, one word and two words.
  In `read` and `ints_read` the exit tells the two constants apart, and in one row
  each constant is chosen.
- **AC-2.** The same in a loop of 3 and of 1,000 rounds, and with a file in place of
  the buffer.
- **AC-3.** A plan that still disagrees about an owner is refused by the build, not
  found by the running program: name the check, and a unit row that reaches it.
- **AC-4.** The right programs of the table stay right, and the objects of the
  examples that build today do not change, or the handoff names each change.
- **Mutation.** Without the repair AC-1 is red with the trap. CI is green.

## Stop

- The value really outlives its owner. Then it must be copied: report it before you
  write that.

Checks: 9 fired: constant against run-time value, bracket against write, and list
match against number test were each measured. 3 fired: the issue files were searched
for the trap text and for the ownership names; one neighbour, named above.
