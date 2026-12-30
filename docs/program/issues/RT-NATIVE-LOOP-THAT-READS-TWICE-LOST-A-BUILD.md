---
id: RT-NATIVE-LOOP-THAT-READS-TWICE-LOST-A-BUILD
title: "A loop that reads twice, once through a procedure with a choice, built natively before UNION-51 and is refused now"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND]
blocks: [RT-NATIVE-A-CHOICE-THAT-WRITES-ANSWERS-A-RECORD]
github: null
origin: "Adversary evt_4jenh5ek3mzyc (hunt of UNION-53), 2026-12-29. Steward-reproduced and framed 2026-12-29. L1b."
---

# A loop with two reads builds again

## Objective

`a_lost` and `a_twice` build natively again and equal `ken run`, and nothing that
UNION-51 made build is lost.

## Fixed inputs (compiler of UNION-53)

`get` reads up to three octets and matches the answer, with a `host_pure` in each
arm.

```ken
proc get_or_keep (words : List Bytes) (kept : Bytes) : HostIO AFull Bytes visits [Console] =
  match words {
    Nil ↦ host_pure AFull Bytes kept;
    Cons _ _ ↦ host_bind AFull Bytes Bytes get (λoctets. host_pure AFull Bytes octets)
  }

-- in go, which calls itself for each word:
host_bind AFull Bytes ExitCode (get_or_keep more last) (λa.
  host_bind AFull Bytes ExitCode get (λb. go more (bytes_concat a b)))
```

- **Refused** with E0079 for `go`, `oriented_segment_split`, "whose root oriented
  segments are not separated by one checked case split" (`erasure.rs`). UNION-50
  builds it, and the answers are right.
- **Seven programs differ in one place each and build with both compilers:** the arm
  is `get` itself, `get` stands first, only one of the two, `get` twice, the arm
  writes, `get` matches in a pure function, and `go` does not call itself.
- **The cause is `RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND`:** a compiler that holds it
  and not `RT-NATIVE-CODE-AFTER-BRANCH-COPIED` refuses both programs too.
- **The repair of `RT-NATIVE-BUILDS-LOST-AFTER-A-PERFORMED-CHOICE` does not cover
  it.** Here is no bracket, and no arm writes.
- **The refusal is older.** Two matches in sequence in a procedure that calls itself
  were refused with this text before, and a landed row pins that.
- **How often:** 1 of 286 random programs whose loops read and keep octets.

Programs, script and results:
`/workspaces/ken/tmp/adversary-scratch/native-build-lost-two-reads-in-a-loop/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the rule performs here that was data
  before, and whether the rule stops short of it or the split takes both matches. If
  the older refusal goes too, the landed row changes with it.
- **AC-1.** All nine programs build and equal `ken run` for 0 to 3 words.
- **AC-2.** What the packages of UNION-51 and the repair above count as won still
  builds.
- **AC-3.** Random programs whose loops read, choose and keep octets, at least 286,
  with UNION-50 and with this code: none that either builds is refused.
- **AC-4.** The rows stand in `cat_rt_native_bind_around_a_performed_bind`. The
  mutation "the rule of today" turns `a_lost` and `a_twice` red. CI is green.

## Stop

- The split for two matches needs another plan for a function that calls itself: then
  the rule stops short of this shape, and the older refusal stays.

Checks: 7 fired: `a_lost` and `a_twice` were built here with UNION-50 (built) and
UNION-53 (refused). 6 fired: the scans of both packages before lack this shape, so
AC-3 names the population that has it.
