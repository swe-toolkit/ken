---
id: VERIFY-IMPORT-HIDES-AN-OPEN-OBLIGATION
title: "ken check calls a proved claim open, and says nothing of an open claim in an imported module"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [VERIFY-CALLER-OBLIGATION-REPORTING]
blocks: []
github: null
origin: "Adversary evt_50zwt183e6fzf, evt_442wp93mf0zc6 and evt_4gbpy5acgwbfz (hunt of UNION-48), 2026-12-29; old gaps. Repeated by the Steward. Steward-framed 2026-12-29. L1b."
---

# The report of open obligations is right

## Objective

`ken check`, `ken run` and `ken native-build` of a program name the open obligations
of the modules that it imports, as they name those of the program's own file. They
name an obligation only if the kernel has no proof of it.

## Fixed inputs (compiler of `4a9f913a7`; the one of UNION-16 is the same)

```ken
pub fn need (x : Int) : Int requires Equal Int x (5 : Int) = x
pub fn wrap (x : Int) : Int = need x
```

| `need` and `wrap` stand | what the three commands say of `wrap` |
|---|---|
| in the program's own file | the open obligation, status unknown |
| in `L`, imported by the program | nothing, and the exit code is 0 |
| in `L`, imported by a catalog module that is checked | the open obligation |
| in `L`, as a compiled library | refused with E0093, "which nobody proved" |

- **A proved claim is called open.** The kernel has a proof of the first line, and
  none of the second, which is false. Both get the same words:

  ```ken
  const blank : Char = (32 : Int)
  const wrong : Char = (55296 : Int)
  ```

  `unknown blank.refinement.0`, `1 open obligation(s), status unknown`. The library
  route tells them apart. A `def` over a refined number of one's own does the same.
- **All eight reports that the catalog gives today are of this kind:** 12 of its 147
  modules name them, and each says that 10, 32, 48, 57, 97 or 120 is a character. So
  no open claim of today's catalog is hidden, and none would be noticed.
- **Where, for the proved claim:** `emit_subset_evidence` in `elab.rs` records the
  obligation and fills its hole with the checked proof. `render_open_obligations` in
  `extract.rs` prints every recorded one and does not ask whether the hole is filled.
  By reading only: `add_obligation_metadata` in `compiler_driver.rs` gives such a
  claim the status `Unknown` in the package too.
- **Where, for the import:** `prepare_isolated_strict_scope_v1` in `modules.rs` calls
  `load_unit` for each import and drops the results. A second call further down in
  the file drops them too. The loader of catalog modules keeps them.
- **The rule exists:** `VERIFY-CALLER-OBLIGATION-REPORTING` says "silence is the
  defect, not success", with dependencies included. Its test covers the catalog
  route only.
- Programs:
  `/workspaces/ken/tmp/adversary-scratch/import-hides-an-open-obligation/` and
  `/workspaces/ken/tmp/adversary-scratch/check-calls-a-proved-claim-open/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Three things:
  - **How the report asks** whether an obligation is proved: by the state of the
    hole in the kernel, not by a name or by the kind of the obligation. Every reader
    of the recorded obligations is listed, with the status in the package.
  - **Which obligations** of imported modules: all of the loaded modules, or those
    that the program reaches. An obligation in an example of a module is not one of
    the program.
  - **How many programs of `examples/` get a report** after the first repair, and
    from which modules. None is expected. State the stream that `run` writes it to.
- **Ruled for AC-0** (`evt_5hpgt44c0jr19`, `evt_7xrb9cq0j891r`): a claim is named
  only if the kernel has no full proof of it; the claims of every loaded module are
  named, each once. A claim whose proof is in its scope, by a `let` or a helper, is
  proved; the open claim that it rests on keeps its own line.
- **AC-1a, first.** `blank` prints nothing and `wrong` prints its line, in `check`,
  `run` and `native-build`; the same for a refined number of one's own, a `requires`
  and an `ensures`, each with a proved and an unproved twin. `ken check` of the
  catalog's 147 modules names no obligation, or the handoff names each one that is
  open.
- **AC-1.** Rows for the three commands with the two functions in an imported
  module, in a module that this one imports, and in the program itself. The text
  names the module and the declaration.
- **AC-2.** The same with a saved check: the first run and the second run say the
  same, also when only a part of the module is loaded.
- **AC-3.** A program whose modules have no open obligation prints what it prints
  today. Exit codes do not change.
- **AC-4.** The second place that drops results is reached by a row, or the handoff
  says why it cannot be.
- **Mutation.** Printing the recorded obligation without asking for its proof turns
  AC-1a red. Dropping the results again turns AC-1 red; dropping them only for a
  saved module turns AC-2 red. CI is green.

## Stop

- After AC-1a a report still appears in several programs of `examples/`.
- A claim is called proved without a proof that the kernel has checked.

Checks: 4 fired: `blank`, `wrong` and `' '` were checked here with the compiler of
UNION-48: a line, the same line, no line. 3 fired: `docs/program/issues` has only the
merged package named above.
