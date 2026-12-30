---
id: LANG-EFFECT-ROW-OF-AN-IMPORTED-MUTUAL-PROC
title: "A program takes an imported proc for pure if the proc belongs to a group that calls each other, and a let drops its output without an error"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS]
github: null
origin: "runtime-implementer evt_65c1e5g7m67w7, found by the census for input/output in libraries, 2026-12-29. Repeated by the Steward on the compiler of UNION-51 the same day. L1."
---

# An imported proc keeps its effects, alone or in a group

## Objective

Module `G` exports `ping`, a `proc` with `visits [Console]` that calls `pong`, which
calls `ping`. In a program that imports it:

```ken
let _ = ping AFull (Suc (Suc Zero)) in host_pure AFull ExitCode ExitCode.Success
```

prints `ping`, as it does if both stand in the program's own file. And
`fn quiet (n : Nat) : HostIO AFull Int = ping AFull n` is refused with E0038.

## Fixed inputs

- **Repeated with `ken run`:** the first prints nothing and exits 0; the second is
  accepted. Programs: `/workspaces/ken/tmp/libio/p/hole/` (`src/U2.ken`,
  `src/U.ken`; controls `U3` to `U8`). A proc that only calls itself is right.
- **Cause, by reading:** `register_declared_effect_row` in
  `crates/ken-elaborator/src/modules.rs` records the row of a group's member under
  its name and not under its identity (`effect_rows_by_id`), which an importer asks.
- **`requires` is not hit:** such a group refuses the clause. The rows that a type
  carries are recorded under both (`join_mutual_carried_rows`).
- **Reach:** no public proc of the catalog is in such a group. In `examples/` 44
  procs are, each within one file, so they work. A user's module is hit.
- A library on main exports such a proc as pure.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows for the two programs above. The same two for a member that states no
  row of its own but is a `fn` in a group of pure functions: accepted.
- **AC-2.** Both rows also with the module read from a saved module.
- **AC-3.** Every place that records a row under a name is listed in the handoff with
  what it records under the identity. A gap found there is closed here.
- **AC-4.** `native-build --library` refuses such a proc with "it has effects", until
  `LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS` admits it.
- **Mutation:** record it only under the name; AC-1 is red. CI is green.

## Stop

- An example or a module of the catalog that checks today is refused.

Checks: 4 fired: both programs were run with the compiler of UNION-51. 7 fired: the
sibling facts of a group's member (`requires`, carried rows) were read.
