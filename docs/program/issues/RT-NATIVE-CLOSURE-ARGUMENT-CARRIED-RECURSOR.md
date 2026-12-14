---
id: RT-NATIVE-CLOSURE-ARGUMENT-CARRIED-RECURSOR
title: "A one-specialization closure-argument program refuses before emission at carried-recursor eligibility: it reads a boundary-environment row under the replaced declaration's raw owner. Relate carried recursors to per-specialization copies"
status: closed
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_13rrr4vzeqc5b on CASL WIP 31d2641d1 (runtime stop evt_g8psk81hxwcr, thr_7ck71nt8tgprv): slice (c). Steward-framed, 2026-12-12."
---

# Carried recursors under closure-argument specialization

## Objective

`ONE_SPECIALIZATION_BRACKET` passes carried-recursor installation and
reaches `define_unit_body` for its closure-argument unit, so CASL's
deferred m2/m4 can run on it.

## Settled inputs (CASL WIP `31d2641d1`)

- **The wall.** `install_carried_recursors` →
  `carried_recursor_ineligibility` → `owner_keyed_facts_at`, whose walk
  (`owner_keyed.rs:262-283`) finds `SynthesizedUse { owner:
  Predeclared(6), seat: 966, role: BoundaryClosureEnvironment }` and
  calls `boundary_closure_crossing_environment(Predeclared(6), 966)`.
  Fn 6 is replaced by CA0, so `aggregates.rs:4911-4939` refuses (N0001,
  labelled RecursiveResidualDispositions; the reader is the
  aggregate-ownership boundary-environment family).
- **Population.** One fail-fast read: owner Predeclared(6), seat 966.
  The plan has CA0 (Declaration, replaces fn 6), CA1 (capturing closure
  at 966, context CA0) and CA2 (capturing closure at 1032).
- **A design question, not a re-key.** Open parts: whether the replaced
  owner's rows are dead or re-issued per specialization; which owner
  `carried_recursor_source_owner` names; whether one carried-recursor
  unit serves every copy.

## Acceptance

- **AC-0 (Architect).** Rule the three parts above before building.
- **AC-1.** `ONE_SPECIALIZATION_BRACKET` reaches `define_unit_body` for
  its CA unit, then builds and runs with the expected result or names
  its first later error with code, site and population.
- **AC-2.** Mutation: revert the carried-recursor change; the row goes
  red at the (c) refusal and restores green. Run CASL's m2 (helper
  forced Predeclared) and m4 (lexical index shift, applications > 0) on
  the row per its tripwire comment; each reddens distinctly.
- **AC-3.** CI is green.

## Stop conditions

- A kernel, surface, catalog or example change is needed.
- A new value representation is needed.
- The first error past the wall is at a CASL-ruled lowering site (the
  helper's six, joins, `verify_entry_frame`, the lexical arm, :15184).

## Closed without build (Architect AC-0 `evt_4zmywz6qrykaq`)

At CASL r2 `8ead06601` the wall above does not exist: `8ca854ba6` deleted
`owner_keyed.rs` and rewrote installation as
`install_host_carried_recursors`, which reads no owner-keyed row. The
one-specialization row already passes installation and stops at the CASL
C4 refusal. Re-framed as `RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION`.
