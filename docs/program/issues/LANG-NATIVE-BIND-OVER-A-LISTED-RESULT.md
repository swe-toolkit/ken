---
id: LANG-NATIVE-BIND-OVER-A-LISTED-RESULT
title: "A procedure that walks a tree made at run time and performs at its nodes does not build natively: E0079 when it binds the result of a child, N0003 when it does not"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN, RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE, RT-NATIVE-RECURSIVE-RESULT-SHARED]
blocks: []
github: null
origin: "research evt_5z1yydbampbwj, found beside RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS; reproduced by the Steward 2026-12-26. Widened 2027-01-02 by adversary evt_2356qvprncq9h, built again by the Steward."
---

# Bind the result for a list of children

## Objective

A procedure that walks a tree and performs its children's work before its own
builds natively, or is refused with a stated reason. It never panics.

## Fixed inputs

- **The program:** `c3.ken` in `/workspaces/ken/tmp/stw-ihc.hgiJ/`. Its core:

```text
Node k kids ↦ match kids {
  Nil ↦ tell "node " k;
  Cons x rest ↦ host_bind AFull Nat Nat (recursive result for rest)
                  (λv. tell "up " (Suc v)) }
```

- `c4` uses `x` in place of `rest`. `ken run` is right for both.
- **The panic:** `crates/ken-elaborator/src/erasure.rs:4750` on `69039e4e6`, "checked
  computational IH call is not enclosed by its slot frame". It comes before the
  native planner.
- **A refusal since `LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT`:** E0079,
  `checked_computational_ih_outside_its_frame`, in place of the panic.
- **Without a bind the walk ends in the planner.** `walk.ken` in
  `/workspaces/ken/tmp/stw-walk.n9gr/` answers the result of its first child and
  writes at the leaves. UNION-99 ends with N0003, "a multi-member result reader has
  no issued producer alternative set" (`planning/static_transition/alternatives.rs`).
  `one_writes`, whose arm for no children only answers, ends with another N0003.
  Three controls build: the tree known to the compiler (`known_tree`), the child
  without a list (`no_list`), the text answered and written by `main`
  (`answers_bytes`).
- The same walk over a plain list, written as a direct call, builds (`c1`, in
  `/workspaces/ken/tmp/research-ihcount.ofBC/p/`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which frame is missing and why the plain list
  has it.
- **AC-1.** `c3` and `c4` equal `ken run`, and so do `w7`, a fold in `HostIO` with an
  effect at each node, and `w9`, a node with a list of lists
  (`/workspaces/ken/tmp/language-tree/`), for 0 to 5 arguments and in the order of
  their effects.
- **AC-1b (controls; `RT-NATIVE-RECURSIVE-RESULT-SHARED` builds them).** `b1`, `b2`
  and `b3` in `/workspaces/ken/.scratch/arch-tree/`, where the function is
  called again on another child inside the match on the list, equal `ken run`.
  `b1` has the shape that gave a wrong number before
  `RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE`, so this package may not land before it
  (`evt_x94t23meqccb`).
- **AC-1c.** `two_nested` in `/workspaces/ken/.scratch/arch-tree/v/`, where a match
  on a second list, inside an arm of the match on the first, reads the first list's
  result for the rest, equals `ken run` for 0 to 3 arguments (`evt_365jkxhq8f21a`);
  it is a control like `pn_opaque`, for the same reason as in AC-1b.
  `pn_opaque.ken` in `/workspaces/ken/tmp/keptarg/p/` has the shape of `b1` without a
  host operation, and equals `ken run` too. `w_two_nested`, `w_two_option` and
  `k_r_two_kids` in `/workspaces/ken/tmp/stw-loopfold.1mqK/` equal `ken run` for 0 to
  2 arguments: a node with two containers, the second matched inside an arm of the
  first. UNION-62 refuses them with `checked_computational_ih_outside_its_frame`;
  `w_two_beside`, where the two matches stand beside each other, builds.
- **AC-1d.** `walk` and `one_writes` equal `ken run` for 0 to 2 arguments, and the
  three controls still do.
- **AC-2.** The repair undone brings back the refusal on `c3`. CI is green.

## Stop

- None beyond the fixed inputs.

Checks: 4 fired: both programs were run, and built to the panic, on this compiler.
