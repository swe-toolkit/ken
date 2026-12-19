---
id: LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW
title: "A dependent let chain checks in constant stack per binding in the elaborator and the kernel, under kernel local definitions (operator K1); unblocks SHA256 AC-1"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [SPEC-DATA-BINARY-SHA256]
github: null
origin: "Operator ruling 2026-12-17: K1 accepted (Steward evt_562wcf4dp1bcr; Architect evt_5nqtehh0a2r9s; AC-0 evt_1sagjmtqg9gz5). SHA256 AC-1 r1 and r2 9ce798729 both withdrawn on the same row's stack overflow (CI run 49750808389, job 153261848857; Steward evt_4b16h6q9exycv). Architect ruling evt_74qx6cj8ahw4t: a crates defect, not a catalog reshape. L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16."
---

# A deep let chain is checked, never aborted

## Objective

A dependent `let` chain checks at the default test-thread stack in
constant stack per binding, in both the elaborator and the kernel, and
each bound value is checked once. This unblocks SHA256 AC-1, whose
`word32_add` overflows the kernel today.

## Settled inputs

- **AC-0 (`evt_1sagjmtqg9gz5`, at `9ce798729`).** The part_3 abort is in
  the kernel. The trigger is `Protocol.Encoding.Word32.word32_add`, not
  `Sha256.ken.md`. The kernel needs 2104 KiB against 2 MiB. The kernel's
  Let arms (check.rs :398-401 and :580-587) substitute `val` into `body`.
  A chain `v_i = g v_{i-1} x` therefore becomes an i-deep nested
  application, which `check_app_spine` (:499) recurses on. Probes, kernel
  only: dependent chain 56/57, nesting without lets 72/73, independent
  lets 256/257. The elaborator's own let walk (check_let :2569 ->
  check_let_once :2643 -> check_result_position :3387) fails near 124.
- **Operator ruling, 2026-12-17: K1.** The kernel context gains local
  definitions, `Γ, x : A := v`. The Let arms check `body` under that entry
  instead of substituting. whnf ζ-unfolds a defined variable only on
  demand. This TCB growth is authorized for that construction only. It
  does not authorize iterating other kernel walks; those stay with the
  held `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH`.
- **The r1 parser site is out of scope.** It becomes its own frame from
  the Architect's held parser-depth carry (`evt_5nqtehh0a2r9s` (c)).
- **K1 is not conservative.** A defined variable has its declared type,
  so K1 rejects some lets the current kernel accepts (`evt_7rngg19fdbcz3`
  1(b)). CI's load of `catalog/`, `examples/` and `conformance/` is the
  measurement. A catalog let that K1 rejects is a stop, not a catalog edit.
- **Known residual, not a blocker.** Let-Inf's `B[v/0]` copies `v` once
  per occurrence of the binder in `B`. A chain whose value mentions the
  previous binder twice, under a dependent body type, grows exponentially.
  The AC-1 fixture mentions it once and cannot see this.
- The package keeps its approved r2 shape. This WP does not change it.

## Order of work

1. **Spec child (spec enclave; scope `evt_3epfk4aqhqjf0`).** Amend spec
   18 §18.1 (context entries carry definitions: Var-Def, δ-local), §18.2
   (Let-Inf transports `B[v/0]`; Let-Check checks under `↑C`), the §6
   metatheory row, the §18.3.1/§18.3.2 Let arms, §18.4, the §11.3 context
   grammar, the 17 §3.2 whnf Var case, and ADR 0005's context clause. It
   states one-way ζ-admissibility (Architect `evt_7rngg19fdbcz3`): if
   `Γ ⊢ v : A` and `Γ, x : A := v ⊢ b : B` then `Γ ⊢ b[v/x] : B[v/x]`,
   plus algorithmic soundness. There is no iff. ζ in 17 §1 is unchanged.
   The CV seeds the two conformance cases of that ruling: (a) accepted,
   (b) rejected. The CV and the Architect review, and a Decision closes
   it.
2. **Build child (language ring), on the spec child's landing.** The
   kernel K1 change: Context (env.rs :26), the two Let arms, whnf's
   variable case and conversion. Also iterate the elaborator let group.
   **Recorded-Eq readers get δ-local parity** (Architect
   `evt_4mx9zhb3hgyc3`). `j_endpoints` (check.rs :869-887) reads recorded
   endpoints only from an `Ascript`. Under K1, J on a let-bound `p` sees
   `Var(p)` and can refuse with BadEliminator where pre-K1 accepted.
   `eq_formation_head` (:835) takes no `ctx`, so it stops at a defined
   variable. Thread `ctx` into it and peel a defined variable's weakened
   value. For an Eq-typed variable, `j_endpoints` may read the formation
   from the declared type. Check the other readers keyed on the same
   syntax: conv.rs:704, obs.rs:1448, and `recorded_eq_endpoints` (elab.rs
   :3983, :4001, :15883, :17113-17114). Update the old-substitution
   comments at elab.rs:2182 and `lang_let_binding_equation.rs:42`. If the
   elaborator context comes to carry definitions, report it: spec 39's
   RLet arm (about line 826) then needs a spec follow-up.
   **Module rewrite (Steward ruling `evt_a9ww4gs6xjc`).** The `RLet`
   body arm of `modules.rs::rewrite_rexpr_inner_rlet` iterates, in
   rewrite order; other arms stay recursive. The handoff lists every
   pass from parse to kernel that recurses on a nested `RLet` body and
   whether it iterates or is measured bounded above 208, and names the
   frame where the next limit aborts.

## Acceptance

- **AC-1.** A synthetic module with one `let` group of 208 bindings
  `v_i = g v_{i-1} x` (4x the measured 52) loads on a stated 2 MiB thread
  with no stack provisioning. Each bound value is checked once.
- **AC-2.** Restoring substitution in either kernel Let arm reddens AC-1,
  and so does restoring the elaborator's let recursion. Removing the
  defined-variable peel in `eq_formation_head`/`j_endpoints` reddens a row
  where J eliminates a let-bound `p : Eq A a b := (refl : Eq A a b)`. Name
  each row and assertion.
- **AC-2b.** Restoring the recursion in `rewrite_rexpr`'s `RLet` arm
  reddens AC-1. Name the row and assertion.
- **AC-3.** Every repository read a new test performs has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stops

Hand back if:
- the fix only raises a stack (`RUST_MIN_STACK`, `Builder::stack_size`);
  see the `stated-stacks` skill;
- the fix touches `catalog/`;
- the kernel change goes beyond local definitions and their ζ step.

Checks: 8 fired: with only the kernel repaired the 208 fixture aborts in
check_let near 124, and with only the elaborator repaired it aborts in the
kernel at 52 (Architect); AC-1 passes only with both. 2 fired: both kernel
Let arms substitute (infer and check), so AC-2 mutates each.
