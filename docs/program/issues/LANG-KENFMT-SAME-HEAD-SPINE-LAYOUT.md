---
id: LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT
title: "Formatter repair: a same-head right-nested application chain that does not fit flat lays its frames at one spine column instead of indenting per level, so legal deep chains fit the 96-column width"
status: ready
owner: language
size: M
tier: T2
gate: architect
depends_on: []
blocks: [SPEC-DATA-BINARY-SHA256]
github: null
origin: "SHA256 AC-1 r3 2f742a6ca failed the formatter-corpus width row (route withdrawn evt_4d7nym8mfzz8q; layout-only respin has no repair, evt_5qkw3fh29j9fg). Architect ruling evt_1vd6mv7k4ct07 (thr_6sbksrk5c4ese): kenfmt moves, the package does not. L1b language, after KERNEL-UINT8. Steward-framed 2026-12-18."
---

# Same-head right-spine layout in `print_application`

## Settled inputs (measured at `417c6abce`)

- Architect ruling `evt_1vd6mv7k4ct07` is the design. It is the authority
  for every layout detail below; read it in full before building.
- `print_application` (`crates/ken-elaborator/src/layout.rs:1744`) builds
  `Doc::concat([head_doc, Doc::concat(continuation).nest(INDENT_WIDTH)])`,
  so a chain's indent grows `INDENT_WIDTH` per nesting level.
- `catalog/packages/Protocol/Encoding/Sha256.ken.md` at `2f742a6ca` (the
  withdrawn SHA256 AC-1 tip, reachable by SHA) has 50 lines over 96 display
  columns, all same-head right chains: `Suc` chains 32 and 64 deep (lines
  130, 209-231, 284-306, 515) and two `Cons Word32 (MkWord32 ...)` chains
  of the K table (lines 2115, 3239). Under today's rule line 231 is 209
  columns.
- The package and its spec do not change: at `2f742a6ca`,
  `spec/50-stdlib/73-protocol-encoding.md` :1163-1170 states
  `sha256_length` with the structural `Suc` chain verbatim.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- Changes (amended, Architect `evt_3yrrhhxdf67pg` Q1): one shared `Doc`
  builder in `layout.rs` taking the frame docs, the leaf doc and the closing
  run; its two callers, `print_application` and the parenthesized-application
  path of `grouped_token_slice` (layout.rs:1029, which prints type position
  via `print_type` → `print_span`); formatter tests; and any formatted
  catalog/example/conformance file whose canonical output changes
  (whitespace only). Each site keeps its own membership test (AST, tokens),
  both applying the rule below.
- **Must not move:** `check_unit_width` and `indivisible_overflow` in
  `crates/ken-elaborator/src/r_layer_tests/formatter_corpus.rs` stay
  byte-identical. A mixed-head chain keeps today's per-level indent.

## Deliverable

A **spine** (amended, `evt_3yrrhhxdf67pg` Q3) is a maximal run of two or
more applications, in term or type position, in which each application is
the last argument of the one before, every application has the same head
token and that token is a `conid` (spec/30-surface/31-lexical.md:587-590),
and every application has the same argument count. Non-last arguments may
vary, so `Suc` and `Cons Word32 <element> <rest>` chains qualify; an
`ident`-headed chain such as `nc9_and a (nc9_and b …)` is not a spine.
`J` is lexically a `conid` and has no exemption. A spine that does not fit
lays its frames at the column of the outermost frame's `(`, built from the
existing `Doc` vocabulary only (`Doc::line`, `group`, `fit_group`). Fill
(amended, `evt_1fxmae68w2c6c`):

> Frames with no arguments other than the next frame (`Suc`) are packed
> fill-style: the line before each is its own `group()`, so a frame starts
> a new line only when it does not fit. Frames with other arguments
> (`Cons Word32 x`) each start a line at the spine column, flat if they
> fit; otherwise their arguments break at spine column plus
> `INDENT_WIDTH`. The leaf is placed like a frame, measured together with
> its closing run. A spine that fits flat prints unchanged.

Packing is decided once per chain by whether the frames carry non-last
arguments; the equal-arity membership rule makes that uniform. Greedy fill
is normative (Q2). The required `sha256_length` output, spine at column 8,
lines of 92, 82 and 46 columns:

```text
    : Equal Nat
        (length Octet (sha256 xs))
        (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
        (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
        Zero)))))))))))))))))))))))))))))))) =
```

## Acceptance

1. **Width, with mutation.** `Sha256.ken.md` at `2f742a6ca`, reformatted,
   passes `check_unit_width` with no exemption it does not already have,
   including both 64-deep `Suc` chains and both K-table chains; the
   `sha256_length` output matches the ruling byte for byte. Mutation: put
   `nest(INDENT_WIDTH)` back on the spine tail; this row turns red on
   `Sha256.ken.md`. Restore.
2. **Canonical.** On every corpus unit, fmt(fmt(x)) == fmt(x) and
   `token_shape` is preserved.
3. **Base/candidate differential.** Format every unit kenfmt formats
   (`catalog/`, `examples/`, `conformance/`, CLI fixtures, the r_layer and
   `crates/ken-elaborator/tests` corpora, including
   `kenfmt_signature_layout.rs` and `cat_kenfmt_c_capstone.rs`) at base and
   at the candidate. Every changed output is a same-head spine that does
   not fit flat; each changed checked-in file is reformatted in this WP
   with `git diff -w` empty. Every changed output must be `conid`-headed.
   New rows: F5, a non-fitting mixed-head chain `f x (g y (h z))`,
   byte-identical to base; F7, a non-fitting same-head chain under an
   `ident` head (the `nc9_and` shape), byte-identical to base.
4. **Term and type agree (F6).** The same non-fitting `Suc` chain, once in
   a term and once in a type at the same starting column, formats
   byte-identically.
5. **Element frames and lexical membership** (`evt_1fxmae68w2c6c`). F8: a
   non-fitting four-element `VCons` chain renders one frame per line at the
   spine column, with no frame head ending a line whose arguments fall
   below it. Mutation: make `packed` unconditionally true; F8 turns red.
   Restore. F9: a non-fitting `J` chain of the `Arguments.ken.md:572` shape
   renders as a spine.
6. **Capstone exemption** (Architect `evt_7hpr6v6x77t62`, code given
   there). `splay_violations` in `cat_kenfmt_c_capstone.rs` stays
   independent of `layout.rs`. A line-start token is exempt from "missing +2"
   only when four conditions hold. Condition 1: it sits exactly at the opener
   line's column. Condition 2: it is the tail argument of its innermost open
   group, by paren matching. Condition 3: that group's head is a conid.
   Condition 4: the token is a `(` frame with the same head spelling, or a
   leaf of a frame, found through the same-line parent or the line anchor.
   The mid-arrow arm is unchanged. Controls, each verdict asserted:
   - P (a four-frame `Cons` spine) passes.
   - N1 (a same-head, same-arity non-tail argument at the column) rejects
     at line 4.
   - N2 (a `Wrap` head mismatch) rejects at line 5.
   - N3 (a frame left of the column) rejects at line 4.
   - N4 (a varid `cons` head) rejects.
   - The mid-arrow and balanced controls are kept.

   Mutation (QA):
   - drop the tail clause: N1 goes green;
   - make clause 4 always true: N2 goes green;
   - change `==` to `<=` in clause 1: N3 goes green;
   - drop the conid clause: N4 goes green.

   Restore after each. The 45 units in 30 files that the sweep rejected
   now pass. QA clears the 23 reformatted expected-output fixtures on the
   candidate.

## Stop condition

Stop and report if (amended, `evt_3yrrhhxdf67pg`): the shared builder
needs a new `Doc` variant or a change to the width predicate; the F6 term
and type outputs differ; any changed output in AC-3 is not a non-fitting
`conid`-headed spine; or a K-table line still exceeds 96.

## Hard-stop inventory

§1a count 3 (Architect owns the count). The held ruling was resolved by
`evt_7hpr6v6x77t62` after research `evt_20vhrcf5v9bb`. That is not a new
stop. The next trigger is 6.

§1b:

1. the spine rule was placed in print_application, but type-position
   chains print through grouped_token_slice; keyed on which printer path
   the chain reaches.
2. greedy fill (P1) and next-frame-at-spine-column after a broken frame
   (P2) cannot both hold in the existing Doc vocabulary; resolved by
   splitting on whether a frame carries its own non-last arguments — keyed
   on frame arity beyond the spine argument.
3. the capstone splay oracle encodes the per-level continuation-indent
   invariant the spine layout deliberately breaks — keyed on which
   independent consumer holds the old layout invariant.

Entries 1 and 3 share a predicate: a site outside layout.rs that
independently holds the per-level-indent invariant and that the rulings
did not enumerate. Closure is a sweep of every such site before the next
ruling, not a recut (Architect `evt_7zcdrrxm59xaz`). Entry 2 is
independent. The sweep `evt_7nrf288922n51` closed the predicate. Exactly
one holder exists, `cat_kenfmt_c_capstone.rs:632-706`, and AC-6 migrates
it.

Checks: 3 fired: kenfmt consumers grepped across crates/*/tests (6 files
name kenfmt or format_ken_md) plus catalog/, examples/, conformance/, CLI
fixtures and r_layer_tests; AC-3 differentials all of them. 4 fired: the
obligation is written in layout.rs's own vocabulary (`Doc::line`, `group`,
`nest`, `print_application` :1744, measured at 417c6abce). 8 fired: the
width criterion is the unchanged `check_unit_width`; today's rule gives 209
columns at line 231, so the AC-1 mutation red is a real observation.
