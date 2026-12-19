---
id: CAT-VECTOR-FIN-DECEQ
title: "Fin n has no DecEq instance, so no tool can use Fin n as a Dependency vertex type. Add a proved `instance DecEq (Fin n)` to Data.Vector.Vector"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [LANG-INSTANCE-HEAD-INDEX-SORT]
blocks: [APP-COREUTILS-TSORT]
github: null
origin: "Architect ruling evt_5q0twye3n90tg item 2 (APP-COREUTILS-TSORT AC-0): a catalog addition in the module that owns Fin; a tool-local instance is refused by the orphan rule. Steward-framed, 2026-12-15."
---

# DecEq for Fin

## Objective

`catalog/packages/Data/Vector/Vector.ken.md` gains a public
`instance DecEq (Fin n)`, with `eq`, `sound` and `complete` proved
structurally over both `Fin` arguments. It adds no postulate and leaves
Vector's trust delta at zero.

## Settled inputs

- **Governing ruling.** Architect evt_5q0twye3n90tg, item 2. It gives the
  home and the shape. A later ruling in that thread governs over it.
- **Home.** Vector defines `Fin` (`FZero`, `FSuc`, :52-55). That satisfies
  the head-owner arm of the orphan check in
  `spec/30-surface/33-declarations.md` §5.3. LawfulClasses reaches nothing
  that imports Vector, so importing `DecEq` and `IsTrue` from it makes no
  cycle.
- **Shape.** The class verbatim, `Core/Classes/LawfulClasses.ken.md:81`:
  `eq : a → a → Bool`, `sound : IsTrue (eq x y) → Equal a x y` and
  `complete : Equal a x y → IsTrue (eq x y)`.
- **Consumer.** APP-COREUTILS-TSORT passes the instance as the `d` of
  `Algorithm.Graphs.Dependency` for `Fin n` vertices, together with
  `fin_finite` from `Data.Finite.Finite`.

## Acceptance

- **AC-0. Elaboration preflight.** Every instance head on main today is closed
  or type-parameterised, and this one has a `Nat` index. Before writing the
  proofs, compile a minimal instance and report whether its head elaborates. If
  it does not, stop (see below). **Stopped 2026-12-15** (evt_14h1n05mtj4g0): the
  head is refused with K0004 because head variables are bound at `Type0`.
  Restart when LANG-INSTANCE-HEAD-INDEX-SORT lands.
- **AC-0b. Import trust, on restart.** Importing `DecEq` from LawfulClasses,
  which declares four `ord_int_*` axioms, may move a consumer's trusted-base
  comparison, such as `lang_sibling_goal_refinement_match_frame.rs:46` ("Vector
  law adds no trust"). This is unmeasured. Measure it before writing the proofs,
  and stop if it moves.
- **AC-1.** The instance is checked in Vector with zero postulates. A catalog
  test applies `eq` to `FZero`/`FZero`, `FZero`/`FSuc` and `FSuc`/`FSuc` at
  `n = 3`, and calls `sound` and `complete` on a concrete pair.
- **AC-2.** Mutations, each red on a named row and green on restore:
  - `eq` returns `True` on `FZero`/`FSuc`;
  - `eq` on `FSuc i`/`FSuc j` returns `True` without comparing `i` and `j`. Each
    must fail to check, at `sound`, not only in a test.
- **AC-3.** The Trust & derivation section names the instance and the imports.
  Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI
  is green.

## Stop conditions

- The instance head does not elaborate. Stop with the elaborator error and
  route the gap to Language. Do not work around it locally (Architect
  ruling).
- The proof needs a postulate, a new trusted base, or a change to
  LawfulClasses.

Checks: 4 fired: `Fin`, `FZero` and `FSuc` are in Vector on main
(:52-55). `DecEq` is `pub class` at LawfulClasses :81, and none of
main's 17 `^instance` heads is Fin. 8 fired: a wrong `eq` would still
pass a test that only calls `eq` on equal arguments, so AC-2's
mutations must fail at `sound`, where the checker sees them.
