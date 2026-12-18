---
id: KERNEL-UINT8-INT-LITERAL-COMPUTATION
title: "The kernel computes closed Int and UInt8 literal arithmetic, comparison and Eq, with one canonical UInt8 literal form (operator 2026-12-17)"
status: ready
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW]
blocks: []
github: null
origin: "Operator ruling 2026-12-17: the kernel computes UInt8/Int (fork evt_6mjqmskebthfy accepted; computation only, no postulates; recorded evt_3j2thxxmd14dw, thr_46xy25hg5bw79). Architect AC-0 design evt_7sspwfcgexbc7 at 82b0de6dd. Language ring (kernel ring down, operator 2026-12-06; K1 precedent). Steward-framed 2026-12-17."
---

# Closed Int and UInt8 literals compute in the kernel

## Objective

A closed Int or UInt8 literal expression reduces in the kernel to its
value, so `Equal UInt8 47 47` closes by `Proved`, two occurrences of the same
UInt8 literal are convertible, distinct literals are refutable, and every
closed instance of an arithmetic premise closes by computation. Open terms
behave exactly as today.

## Settled inputs

- **Operator, 2026-12-17.** The kernel computes on UInt8 and Int. Value is
  measured over the code Ken needs (codecs, cryptography, compression),
  not the code it has. This authorizes computation arms only. It adds no
  postulate and no new primitive; `trusted_base()` is unchanged.
- **Architect AC-0 `evt_7sspwfcgexbc7` (at `82b0de6dd`) is the design.**
  In short:
  - UInt8 canonical literal: `int_to_uint8_raw (IntLit n)`, 0 <= n <= 255,
    learned through one checked `register_uint8_literal_carrier`.
    `raw (IntLit 300)` stays stuck; it never wraps.
  - Arms: `add_int`, `sub_int`, `mul_int`, `eq_int`, `leq_int`; `div_int`
    and `mod_int` truncated and only for a nonzero divisor;
    `uint8_to_int`; `add_uint8` only when the sum is <= 255;
    `wrapping_add_uint8`; `Eq UInt8 v w` to Top or Bottom.
  - Every arm fires only when every operand, after whnf in ctx, is a
    canonical literal. Otherwise the call is neutral.
  - Arms are keyed by GlobalId through one `register_literal_operation`
    registry; the existing `leq_int` arm moves onto it.
  - Every UInt8 literal emission site moves to the canonical form in this
    WP. Measured: 12 non-test `PrimReduction::Literal` sites; `num_values`
    is read in 7 crate source files. Other numeric widths keep fresh
    opaque identity.
- **Not in scope (operator forks, posed 2026-12-17).** Bitwise operations
  (no primitive exists) and discharge of open premises such as
  caret_high `low` (needs range, section and order laws, or a finite
  UInt8 eliminator). Computation does not discharge `NoOvfAddUInt8`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Order of work

1. **Spec child (spec enclave), after the K1 spec child closes.** Amend
   16 §2.2 (arm table and canonical form, beside the `leq_int` rule), 17
   conversion (the Eq-at-UInt8 arm), 18a (rows for `uint8_to_int`,
   `int_to_uint8_raw`, the Int operations and `add_uint8`), and ADR 0013
   Layer 2. Conformance seeds one accept and one neutral case per arm,
   plus `raw 256`, `add_uint8 200 100` neutral, `div_int 7 0` neutral and
   `mod_int (-7) 3 = -1`.
2. **Build child (language ring), after the K1 build child lands.** Both
   edit conv.rs `whnf_progress_mode` (App arm here, Var arm there).
   Implement the registrations, the arms, and the emission-site move from
   the landed spec child.

## Scope

- Kernel: the two registrations, the arms in `whnf_progress_mode`, the
  Eq-at-UInt8 arm beside Int's Layer-2 arm.
- Elaborator and every other UInt8 literal emission site: emit the
  canonical form.
- Refl sugar is unchanged (Architect `evt_5phhe979c13t2`, superseded by
  `evt_5mdx5jqdysnhn`, option C). A closed literal Eq goal reduces to Top
  and closes by `Proved`, as spec/50-stdlib/55-lawful-functors.md §3.2
  requires; `Refl` stays refused there. elab.rs Refl handling is
  byte-identical with base `4a015087a`.
- Proved migration (Steward scope, in this WP for atomicity; the
  Architect's earlier "no catalog edit" call `evt_yja009teeh0s` is
  withdrawn). Load the patched tree over catalog/, examples/,
  conformance/ and the crates/*/tests fixtures. Each refusal
  `TypeMismatch "Refl expects an `Eq`-shaped goal"` at a site green at
  base is a migration site: replace that `Refl` token with `Proved`,
  nothing else. Known: rt_native_decision_normalization_singleton.ken:11
  (`theorem one_refl : Equal UInt8 one one = Proved`), Path/Posix.ken.md:450,
  Path/Name.ken.md:379, TreeMirror (census `evt_6n4vp7fv2gzhm`). The
  omega_erasure.rs:1314 pin moves its expected leaf to
  `Term::const_(env.env.tt_id(), Vec::new())`; its invariant is unchanged;
  stop and post the exact term if it differs, never loosen the assert. The
  handoff lists every edited line.
- Must not move: interpreter and runtime evaluation (the canonical shape
  is already an identity there, eval.rs:2596, runtime primitive.rs:98);
  open-term behaviour; `trusted_base()`.
- Spec child also corrects the stale claims about which operations
  compute in kernel WHNF (14, 18, 35, 42, conformance minimality, plus a
  mechanism sweep); the handoff lists every extra path. Steward ruling
  `evt_7pqhn7v4cwgj`.

## Acceptance (build child)

1. **Differential.** For each UInt8 arm, the kernel's normal form equals
   eval.rs on all 256x256 operand pairs (in-range results; out-of-range
   `add_uint8` stays neutral). For each Int arm, the same over a boundary
   set covering signs, zero and values above 2^64.
2. **Neutral and census.** For every arm, a row with one operand a
   variable, and one with `raw (IntLit 256)`, stays neutral, and `Eq UInt8`
   on it does not reduce. After prelude and catalog load, no
   `Primitive{Literal}` of type UInt8 exists. K1 row (kernel level,
   Architect `evt_54dfvng65khyq`; a surface `let` is opaque by design): a
   kernel `Term::Let` binding `k := 47` at UInt8 checks
   `Refl : Eq UInt8 k 47`.
3. **Guards bite.** One mutation per arm guard (range bound, zero divisor,
   overflow bound, non-literal operand) reddens its named row.
4. **Closed literal goals close by `Proved`** (`evt_5mdx5jqdysnhn`). R1:
   `one_refl` (now `= Proved`) passes both consumers, the ken-cli singleton
   test and `runtime_normalization_empty_folds_preserves_singleton_proof`.
   R2: `theorem t : Equal Int 1 1 = Proved` checks, and `= Refl` is refused
   with "Refl expects an `Eq`-shaped goal". R3: `Equal UInt8 1 2 = Refl` is
   refused, and `= Proved` is also refused. R4: (a) `Equal UInt8 1 1 =
   Proved` checks; (b) `Equal UInt8 1 1 = Refl` is refused with "Refl
   expects an `Eq`-shaped goal"; (c) `theorem o (x : UInt8) : Equal UInt8 x
   x = Refl` checks. Mutations: (i) re-apply the candidate-v2 elab.rs Refl
   hunks: R4(b) and Pair rows 0/1 of `pair_floor_beta_eta_are_definitional`
   go red; (ii) make literal emission non-computing (revert the carrier):
   R4(a) goes red. Record every result exactly.
5. **Examples base comparison** (merge precondition, Steward-authorized).
   The six rosetta files that fail on the candidate (four name-resolution
   errors for `concat`, `eq`, `list_append`; two open obligations at g252
   in fizzbuzz and letter-frequency) are run at base `4a015087a` and on the
   candidate; any file green at base and red on the candidate is a stop.

## Stop condition

Stop and hand back if a catalog, example or conformance load that is green
today goes red under the canonical form and is not a Proved migration site
(a red site with any other error kind or reason, or one `Proved` does not
close, is a stop), if an emission site cannot be
moved without a new Term variant, or if any arm would need a postulate.
Also stop if R1 fails (give the exact error), or if another elaborator
site that matches Eq after whnf refuses a closed literal goal that
`Proved` does not close: the Architect rules that as a class, not seat by
seat.

## Hard stops

§1a count 2 (Architect `evt_5mdx5jqdysnhn`, advancing). §1b:

1. Refl sugar refused a goal of equality origin whose whnf is Top (closed
   literal Eq at UInt8) - keyed on the goal's whnf head, not its stated
   equality. (population: one_refl fixture; catalog Path.Posix
   path_slash_is_slash :450, Path.Name, TreeMirror)
2. Refl-sugar Top admission collided with the spec-pinned Proved/Refl
   discrimination (55 §3.2) at closed Bool projections - keyed on the
   goal's whnf head with no carrier distinction. (population:
   pair_floor_beta_eta_are_definitional rows 0/1)

Entries 1 and 2 share one cause (Refl treated as the terminal for a Top
goal, against 55 §3.2); option C removes it.
