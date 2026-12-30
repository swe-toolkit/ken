---
id: LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM
title: "A native build refuses with E0074 a fold over a tree whose children stand inside a pair"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: [APP-KV-SERVICE-RUNS-NATIVELY, LANG-NATIVE-CHILDREN-CHOSEN-AT-RUN-TIME, LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN]
github: null
origin: "foundation-implementer 2026-12-29, evt_6xsd0rf78wrt9 section 4. Cause corrected by foundation-implementer 2026-12-30, evt_3gg71kd12v5j0. L1b."
---

# The result for a child inside a pair

## Objective

A program reads `recursive result for p`, where `p` is a pair that holds a child of
the tree. It builds natively and equals `ken run`. `kv_service` gets past this
refusal.

## Fixed inputs (compiler of UNION-57)

The id is from the first report, which blamed the arm. The arm has no part in it.

| Program | Native |
|---|---|
| a tree with a list of labelled children, read in an arm (`a_pk.ken`) | refused, E0074, "missing required nested_lifted_ih_use metadata" |
| the same without any arm, `main` looks at the second element (`o_pk_tail.ken`) | refused, same words |
| the same, the list made from the arguments (`o_pk_run.ken`) | refused, same words |
| the children not in pairs (`a_kids.ken`) | builds, equal |
| the result for the child not read (`a_pk_unused.ken`) | builds, equal |
| `examples/kv_service/kv_service.ken` | refused, same words |

- **The place:** `project_lifted_ih_uses` (`checked_core/lifted_ih.rs`) refuses on
  purpose where the element is not itself the child.
- **The refusal is pinned** by `the_result_for_a_child_in_a_pair_type_does_not_build`
  in `rt_native_fold_over_a_runtime_tree`. That row names what retires it: a lifted
  position that names a projection inside a field.
- **It stops `kv_service`:** a JSON object is a list of pairs of a name and a value,
  and `render` reads the result for each.
- Programs: `/workspaces/ken/tmp/fi-nested-use-ev/`; the first two,
  `/workspaces/ken/tmp/stw-kvlog.3EwM/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The form of a position inside a field, and which
  shapes it covers: first part, second part, a pair in a pair, an option or a list of
  pairs, a pair with a proof beside the child.
- **AC-1.** `a_pk.ken`, `o_pk_tail.ken`, `o_pk_run.ken` and `z_encode.ken` build and
  equal `ken run`. The pinned row becomes a row that builds, with its four values.
  A tree whose two sides hold different numbers shows that no part is exchanged.
- **AC-2.** `kv_service` no longer ends in E0074. The handoff names what stops it
  next.
- **AC-3.** The refusal stays for a use whose record is really missing: a unit row.
  Each shape that AC-0 leaves out keeps a refusal with a code, never a wrong value.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The position would have to be invented where the step does not know it.
- The repair needs a new kind of term in the checked core. Then report the size.

Checks: 9 fired: `o_pk_tail.ken` separates the arm from the part of the list that is
compiled; the first report had moved both at once.
