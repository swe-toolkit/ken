---
id: LANG-KENFMT-SPINE-BINDER-ARROW-CHAIN
title: "Formatter regression: a binder type whose arrow chain contains a same-head spine puts two or more domains on one line, breaking the one-domain-per-line rule for broken arrow chains"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_29n0hbd333qkw, a regression from LANG-KENFMT-SPINE-SUB-RUN-EXTENT (landed 3784ab1e5); the parent formatter 6e91925e3 conformed. Measured product defect: the wrong form is a fixed point and passes ken fmt --check, so fmt gates lock it in. L1b language, next after LANG-ELAB-NESTED-PATTERN-ARITY-PANIC routes. Steward-framed 2026-12-19."
---

# One domain per line around a spliced spine

## Objective

`ken fmt` prints a broken arrow chain in a binder type with one domain per
line when one of the domains is a same-head spine, as
`spec/30-surface/31-lexical.md:257-258` requires. The spine still packs as
LANG-KENFMT-SPINE-SUB-RUN-EXTENT made it pack.

## Fixed inputs (main `caa6ed609`)

- The rule: `31-lexical.md:257-258`, "In a broken arrow or dependent-pair
  chain, each domain occupies one line and each continuation line begins
  with the arrow". It does not change.
- The repro is in `evt_29n0hbd333qkw`. S is the twelve-deep
  `Option (... (Option Int))` from Architect ruling `evt_501y993srfwbr`.
  The two failing inputs are:
  `fn b2 (f : S → Int → Bool) : Int = 0` and
  `fn b (f : Int → Bool → S) : Int = 0`.
  At main, `→ Int → Bool` stays on one line in b2, and `Int → Bool → Option`
  stays on one line in b.
- The reported cause is `sub_run_spine_slice`
  (`crates/ken-elaborator/src/layout.rs:1395`), reached through
  `consistent_token_slice` (:1331). Each non-spine piece is printed by
  `rest` on its own (:1466, :1477), so each makes its own flat-or-break
  choice. The enclosing chain's break is no longer one group.
- Controls that already conform: the same chain as an axiom type or a
  result type, and a constructor field `MkD : Int → Bool → S → Nat → D`.
  These break at the AST level before reaching the token path.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- Changes: `crates/ken-elaborator/src/layout.rs` (the token-path spine
  splice only), formatter tests, and any catalog, example or conformance
  file the repair re-canonicalizes. Re-canonicalization is whitespace-only
  and lands in this WP.
- **Must not move:** every layout pinned in
  `kenfmt_spine_sub_run_extent.rs`, and `check_unit_width` and
  `indivisible_overflow` in
  `crates/ken-elaborator/src/r_layer_tests/formatter_corpus.rs`.

## Deliverable

Make the splice keep the enclosing arrow chain's break decision. When the
chain breaks, every depth-0 `→` in the slice starts its own line, and the
spine domain packs within its own line or lines. The Adversary names two
candidate mechanisms: keep the enclosing chain's break group when
splicing the pieces, or exempt slices with a depth-0 arrow and let the
arrow-chain layout place the spine. Take the choice to the Architect at the
pre-implementation consult; it is a design call.

## Acceptance

1. **Positive.** Pinned expected outputs for both repro inputs: one domain
   per line, each continuation line starting with `→`, and the spine
   packed as in the SUB-RUN-EXTENT pins. Each output is a fixed point.
2. **Differential.** A binder chain with no spine (`(f : Int → Bool →
   Nat)` padded past the width) and the three conforming controls above
   print byte-identically at the WP base and the candidate.
3. **Mutation.** Revert only the splice change. AC-1 must go red on both
   inputs, and every SUB-RUN-EXTENT pin must stay green.

Local runs are scoped to the formatter test binaries you touched.

## Stop condition

Stop and hand back if either of these happens:
- Conforming to 257-258 around a spine needs a spec choice the rule does
  not settle, such as where the spine's continuation lines sit relative to
  the arrows.
- The repair moves a layout outside binder arrow chains.
