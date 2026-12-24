---
id: RT-INTERP-NESTED-FIELD-MATCH-RUNS-RECURSION
title: "In ken run, a match that only opens a nested field runs the whole recursion under it, and can stop a program with a fault it never asked for"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES]
blocks: []
github: null
origin: "Adversary evt_7f2hb5amv728d, finding 1; older than 171d7ebe6. Reproduced by the Steward, 2026-12-23. Steward-framed 2026-12-23."
---

# Opening a nested field does not run the recursion

## Objective

A match on a field such as `Box Rose` or `List R2` runs the recursion under it
only when an arm uses a recursive result.

## Fixed inputs

```ken
data Box a = MkBox a
data Rose = Tip Int | Join Int (Box Rose)

fn go (t : Rose) : Int = match t {
  Tip n ↦ div_int 14 n;
  Join k b ↦ match b { MkBox p ↦ 7 }
}
```

The tree is built at run time and ends in `Tip 0`. The right answer is 7: the
kernel accepts that equation and rejects `eight`.

| `Join` arm | `ken run` | native |
|---|---|---|
| `match b { MkBox p ↦ 7 }` | zero divisor | 7 |
| `7` | 7 | 7 |

- `List R2` in place of `Box Rose` faults in `ken run` too.
- On a literal tree the native program traps as well (the Adversary's result,
  not rerun here).
- **Cause, by reading:** the match on `b` compiles to an eliminator whose
  scrutinee is the generated recursive result and not `b`
  (`crates/ken-elaborator/src/elab.rs:8620`). So the result's variable occurs
  in the method whatever the arms do, and the interpreter counts it as read.
- `dd2102544`, the repair this depends on, keeps that test. The Adversary ran
  its build: the four programs still fault.
- Spec 42 §3.3 says that a result is unread when "its variable does not occur
  in the selected method". By that wording this result is read.

Programs: `/workspaces/ken/tmp/nested-result-read/` (`y_nouse`, `q_list`,
`z_*`, `t_*`). The argument `a` gives a zero divisor and `aaa` gives 2.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Rules when such a result counts as read,
  which side changes (what the elaborator emits, or the interpreter's test),
  whether the native trap on a literal tree has the same repair, and whether
  the sentence in 42 §3.3 needs a correction. A correction goes to the spec
  enclave as its own change.
- **AC-1.** Each program above answers 7 in `ken run`, and an arm that does use
  the recursive result still faults.
- **AC-2.** Undoing the repair reddens a `Box` row and a `List` row.

## Stop

The repair changes the kernel's reduction, or the order of effects.

Checks: 7 fired: the pending repair was run against these programs and does not
cover them. 8 fired: the same programs with divisor 2 answer 7, so the failure
is the fault and not the program.
