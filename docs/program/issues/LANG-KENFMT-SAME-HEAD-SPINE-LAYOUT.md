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
`ident`-headed chain such as `nc9_and a (nc9_and b …)` is not a spine. A
spine that fits flat prints unchanged. One that
does not fit lays every frame at the column of the outermost frame's `(`,
packed fill-style (break before a frame only when it does not fit), built
from the existing `Doc` vocabulary (`Doc::line()` in a per-separator
`group()`). A frame whose own arguments break breaks them at spine column
plus `INDENT_WIDTH`; the next frame starts a new line at the spine column.
The leaf and its closing-paren run end the last frame line only when they
fit there; otherwise they take their own line at the spine column. Greedy
fill is normative (Q2). The required `sha256_length` output, spine at
column 8, lines of 92, 82 and 46 columns:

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

## Stop condition

Stop and report if (amended, `evt_3yrrhhxdf67pg`): the shared builder
needs a new `Doc` variant or a change to the width predicate; the F6 term
and type outputs differ; any changed output in AC-3 is not a non-fitting
`conid`-headed spine; or a K-table line still exceeds 96.

## Hard-stop inventory

§1a count 1 (Architect owns the count).

§1b:

1. the spine rule was placed in print_application, but type-position
   chains print through grouped_token_slice; keyed on which printer path
   the chain reaches.

Checks: 3 fired: kenfmt consumers grepped across crates/*/tests (6 files
name kenfmt or format_ken_md) plus catalog/, examples/, conformance/, CLI
fixtures and r_layer_tests; AC-3 differentials all of them. 4 fired: the
obligation is written in layout.rs's own vocabulary (`Doc::line`, `group`,
`nest`, `print_application` :1744, measured at 417c6abce). 8 fired: the
width criterion is the unchanged `check_unit_width`; today's rule gives 209
columns at line 231, so the AC-1 mutation red is a real observation.
