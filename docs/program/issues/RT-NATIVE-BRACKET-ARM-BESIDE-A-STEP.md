---
id: RT-NATIVE-BRACKET-ARM-BESIDE-A-STEP
title: "native-build refuses a procedure whose one arm opens a resource and whose other arm performs one step, depending on where it is called: UnsupportedRouteEdge, or N0003 plain Match branches declare different recursive body units"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP]
blocks: [RT-NATIVE-BUFFER-OR-WRITE-AFTER-A-WRITE-IN-A-BUFFER]
github: null
origin: "verify-implementer evt_5040nmftv5dsj, reduced by the Steward 2026-12-27. Verify lane."
---

# One arm opens a resource, the other performs one step

## Objective

A procedure matches on its argument. One arm opens a resource, closes it and
answers; the other writes or closes something. A call of it builds natively
wherever it stands, and equals `ken run`.

## Fixed inputs

Programs, logs and the runners `one.sh`, `main.sh` and `later.sh` are in
`/workspaces/ken/tmp/stw-p1c.zafa`. In the four small ones, `pick args` is this,
with the types left out:

```ken
match args {
  Nil ↦ host_bind (withBuffer (1 : Int) (λ_. passed)) (λ_. host_pure (Ok MkUnit));
  Cons a _ ↦ write a
}
```

| Program | Where `pick` is called | Native |
|---|---|---|
| `once_plain` | once, in `main`'s chain | builds, equal |
| `once_outer` | once, in the body of a buffer | refused, `UnsupportedRouteEdge` |
| `twice_plain` | in both arms of a match on a write's answer | refused, the same |
| `twice_outer` | the same, in the body of a buffer | builds, equal |
| `p1-C` | in both arms of a match, in a child's body; the step closes a pipe | refused, N0003 "plain Match branches declare different recursive body units" |

- The same results came from three compilers: main after UNION-28, LATER-STEP
  `a18474480`, and the work in progress of
  RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM.
- With a read from the pipe or from a file in place of the close, `p1-C`'s
  relatives build (`/workspaces/ken/tmp/red/fresh`).
- **Two reports with the same texts, cause not compared:** `chmod` stops with
  `UnsupportedRouteEdge`; a performed choice followed by a stored one stops with
  the N0003 text (Architect, `evt_36gcftkz713k6`).
- It is a refusal, never a wrong answer.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the route edge that is not supported, why the
two places of the call swap the result between `once` and `twice`, and whether
`p1-C` has the same cause. Then the repair. A second cause goes back to the
Steward as a package of its own.

## Acceptance

- **AC-1.** `once_outer` and `twice_plain` build and equal `ken run`, output and
  exit code, with 0, 1 and 2 operands. The two that build today still do.
- **AC-2.** `p1-C` builds and agrees, or AC-0 shows that its cause is another one.
- **AC-3.** The arm that is not chosen opens nothing, and the buffer is released
  before the caller goes on: one row, by the order of the host operations.
- **Mutation.** Undoing the repair brings the refusal back on AC-1. CI is green.

## Stop

- The repair only admits the edge, without the owner that settles its answer.

Checks: 4 fired: `ken run` runs all four small programs, and the two that build
print the same natively. 9 fired: number of calls and the outer buffer were varied
separately, and neither alone decides the result.
