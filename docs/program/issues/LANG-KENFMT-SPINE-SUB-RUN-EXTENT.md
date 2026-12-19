---
id: LANG-KENFMT-SPINE-SUB-RUN-EXTENT
title: "Formatter repair: a same-head spine that is not the whole printed unit (a type after `:` with a trailing `=`, an arrow codomain, a binder type, a let annotation, an infix operand) falls back to the ordinary application break instead of the spine layout"
status: active
owner: language
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_4xhztznymsj87 (31-lexical vs ken fmt, mid-line spine). Architect ruling evt_501y993srfwbr (thr_7y85t4hp92bdk): option (a), formatter repair; 31-lexical at 64ffcce40 unchanged. L1b language, after KERNEL-UINT8 routes and before ARITY-PANIC resumes (language-leader evt_t4tszftw38q9). Steward-framed 2026-12-19."
---

# Spine recognition at the application's extent

## Settled inputs (measured at `3e761f8ee`)

- Architect ruling `evt_501y993srfwbr` is the design. Read it in full
  before you build. It gives the mechanism, the six measured failing
  members, the three conforming controls, and the pinned expected output.
- The spine rule is `spec/30-surface/31-lexical.md` as landed at
  `64ffcce40` (SPEC-SURFACE-LEXICAL-SAME-HEAD-SPINE). It does not change.
- `token_same_head_spine` (`crates/ken-elaborator/src/layout.rs:1988`)
  recognizes a spine only when the whole slice is the application. It sets
  plain=false on a trailing `=` or on a leading token that is not a
  conid, and returns `None`. `grouped_token_slice` (layout.rs:1110, with
  the fallback at :1165-1187) then prints head plus segments.
  `print_decl_with_body` (layout.rs:868) cuts the clause slice at `=`, so
  the result type of `fn s (x : Int) : T = s x` arrives with `=` attached.
- The AST path, `print_application` (layout.rs:1831), recurses into each
  argument and already conforms (Architect `evt_2ty3jkpz1gvn5`). Member 6,
  `x + S`, is an `EBinOp` printed from tokens (`print_span`, then
  `grouped_token_slice`), so it is a token-path member.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- Changes: `crates/ken-elaborator/src/layout.rs` (the token-path
  fallback only), formatter tests, and any catalog, example or
  conformance file the repair re-canonicalizes. Re-canonicalization is
  whitespace-only and lands in this WP.
- **Out of scope** (ruling carries (c) and (d)): qualified, brace or
  bracket non-last arguments, and doubled parentheses.
- **Must not move:** `check_unit_width` and `indivisible_overflow` in
  `crates/ken-elaborator/src/r_layer_tests/formatter_corpus.rs`.

## Deliverable

Amended per Architect `evt_2ty3jkpz1gvn5` (Steward `evt_w4venzp5j3pj`).

Close the predicate, not the six sites. The repair is the depth-0 conid
sub-run search on the token path only. It covers both token call sites of
`token_same_head_spine`: `grouped_token_slice` (layout.rs:1139) and
`consistent_token_slice` (:1325). Wherever a slice falls through to the
ordinary break, find each depth-0 sub-run that starts at a conid and
continues through atomic or balanced-parenthesized arguments, and try
`token_same_head_spine` on that sub-run. Leading tokens (`x :`, `→`, `×`)
and trailing tokens (`=`, `{`) keep their existing layout around it.

There is no AST-path change; the earlier "plus the AST operand case" is
withdrawn. Member 6, `x + S`, is an `EBinOp`, which is printed from tokens
(`print_span`, then `grouped_token_slice`), so it fails on the token path
and the token repair closes it. The AST path already reaches every
sub-run: `print_application` recurses into each argument.

First step: grep, at the WP head, every caller of `grouped_token_slice`
and `consistent_token_slice` that receives a type-bearing slice. That
includes the four positions the ruling has not measured: constructor
field types, requires/where clauses, lambda binder annotations, and the
`×` operand. Run the fix's criterion on each one.

## Acceptance

1. **Pinned vector** (positive control). `ken fmt` on input
   `fn s (x : Int) : Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option Int))))))))))) = s x`
   produces byte-for-byte:
   ```
   fn s
         (x : Int)
       : Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option
         (Option Int))))))))))) =
     s x
   ```
2. **Class rows.** Members 2 to 6 of the ruling (const type, arrow
   codomain, binder type, local let annotation, term infix operand) each
   get a regression row. Each row shows the outermost frame packed on its
   first line, every later line at the enclosing syntax's indentation, no
   frame aligned to a mid-line column, and idempotence. Add a row for
   each unmeasured position from the first step that the sweep shows is
   type-bearing.
3. **Controls stay byte-identical.** The ruling's three conforming
   controls (axiom result type, term spine at line start, parenthesized
   term spine as an argument) produce unchanged output. Three AST
   controls are added (Architect `evt_2ty3jkpz1gvn5`), one line each,
   where S is the 18-deep `Suc (... x)`:
   `fn a (x : Nat) : Nat = f x (S)`, `fn b (x : Nat) : Nat = Pair x (S)`
   and `fn e (x : Nat) : Nat = add x (S)`. Each formats, before and after
   the repair, as the ruling shows for `f` (`Pair` and `add` differ only
   in the head):
   ```
   fn a (x : Nat) : Nat =
     f
       x
       (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
       x))))))))))))))))))
   ```
   Name these test binaries for local runs:
   `crates/ken-cli/tests/cat_ken_fmt.rs`, `crates/ken-cli/tests/ken_fmt.rs`,
   and the formatter_corpus r-layer tests. Everything else is CI.

## Stop condition

Hand back with evidence if a sub-run spine cannot be laid out without
changing the layout of the leading or trailing tokens, or if a swept
position needs a layout the spec rule does not state.

Checks: 2 fired: the guard is the whole-slice requirement in
token_same_head_spine. Its fan-in is the ruling's six members across the
token and AST paths, plus four unmeasured type positions assigned to the
first step. 7 fired: the pinned vector is the ruling's re-run of the
counterexample, and it matches the axiom control's measured layout. The
sibling sweep is AC-2.

SYMPTOM INVENTORY (append one line per hard-stop; never rewrite history)
1. capstone splay detector's same-head spine exemption found the parent frame only among first-on-line tokens; a mid-line outer head (after `: ` or `→ `) left the leaf unexempted — keyed on the parent head's line position
