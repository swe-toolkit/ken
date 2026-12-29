---
id: RT-NATIVE-BUILDS-LOST-AFTER-A-PERFORMED-CHOICE
title: "Two ordinary programs with a choice and a bracket built natively before UNION-51 and are refused now, one with 'please report this compiler bug'"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND]
blocks: []
github: null
origin: "Adversary evt_ckc3j1ebdtd7 (hunt of UNION-51), 2026-12-29. Steward-bisected and framed 2026-12-29. L1b."
---

# Programs that built before build again

## Objective

Both programs build natively again and equal `ken run`, and nothing that UNION-51
made build is lost.

## Fixed inputs (main `2b386838f`, UNION-51)

**First: a choice that may write, then a buffer whose body writes.** N0003, "a
generated emission context declares two members for one continuation coordinate"
(`planning/static_transition/continuations.rs`).

```ken
proc go (n : Int) : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode
    (match leq_int n 1 { True ↦ says b"few\n" n; False ↦ host_pure AFull Int n })
    (λk. host_bind AFull Closed ExitCode
      (withBuffer AFull Int Int 8 (λ_. writes n))
      (λ_. host_pure AFull ExitCode (code k)))
```

- It needs an arm that writes and hands on the function's own parameter, and a step
  in the bracket's body. `c_part`, `c_fixed`, `b_bind` and `b_quiet` differ in one
  place each and build.

**Second: a choice between plain steps, then a bracket, in one arm beside an arm that
writes.** E0079, `checked_bracket_marker_wrong_route`, "a finalizer checked node
reached the static acquire Effect" (`erasure.rs`). Programs `d_opens` and `a_two`.

- `a_pure` (no choice in front of the bracket) and `a_right` (the binds nested to the
  right) build.

**The cause is `RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND`:** a compiler that holds that
package and not `RT-NATIVE-CODE-AFTER-BRANCH-COPIED`
(`/workspaces/ken/tmp/bpb/fin48/ken`) refuses `b_flat` and `a_two` with the same
texts. UNION-50 builds all twelve programs.

**How often:** of 160 random programs with binds, choices, brackets and recursion,
UNION-51 lost two and won two.

Programs, script and both results:
`/workspaces/ken/tmp/adversary-scratch/native-build-lost-after-a-choice/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** For each program: what the new rule performs
  that was data before, and why the plan or the marker does not follow. Then the
  form: the rule stops short of these, or what follows it takes them.
- **AC-1.** All twelve programs build and equal `ken run` on 0 to 3 words.
- **AC-2.** `e1` and `c1` of the package before still build, and so does every
  program that its handoff counts as won.
- **AC-3.** 160 random programs of the Adversary's generator and the scan of the
  package before, against UNION-50 and UNION-51: none that either builds is refused.
- **AC-4.** The rows stand in `cat_rt_native_bind_around_a_performed_bind`. The
  mutation "the rule of today" turns both programs red. CI is green.

## Stop

- The two have different causes and one needs another plan for the function: land the
  other alone.

Checks: 7 fired: two compilers between UNION-50 and UNION-51 were run on both
programs. 6 fired: the scan of the package before found no lost program, so AC-3
names a second population.
