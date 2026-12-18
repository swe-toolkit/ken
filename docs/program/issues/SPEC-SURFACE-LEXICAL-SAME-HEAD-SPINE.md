---
id: SPEC-SURFACE-LEXICAL-SAME-HEAD-SPINE
title: "Amend the canonical-form application rule in spec/30-surface/31-lexical.md to state the same-head spine layout the formatter now prints (KENFMT 926050a19), so /spec and the landed formatter agree"
status: ready
owner: spec
size: S
tier: T2
gate: conformance-validator
depends_on: [LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT]
blocks: []
github: null
origin: "Spec and formatter disagree after the KENFMT landing 926050a19: Adversary evt_5z8grtnnndd0b, measured against 31-lexical:267-270. The layout is Architect-ruled (evt_1vd6mv7k4ct07, evt_3yrrhhxdf67pg, evt_1fxmae68w2c6c). Spec lane. Steward-framed 2026-12-18."
---

# The same-head spine in the canonical-form text

## Objective

`spec/30-surface/31-lexical.md` states the layout `ken fmt` prints for a
same-head right-nested application chain, so a conformance row written
from the spec agrees with the landed formatter.

## Settled inputs (origin/main `926050a19`)

- **The conflict.** 31-lexical:267-270 says a broken application puts each
  argument on its own continuation line, indented one level, and nests
  compound arguments relative to their enclosing syntax. The landed
  formatter (`crates/ken-elaborator/src/layout.rs`, `spine_doc`) lays the
  frames of a spine at one column, and packs `Suc`-style frames fill-style.
- **The ruled behaviour.** The Deliverable section of
  `docs/program/issues/LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT.md` is the
  Architect-ruled definition: what a spine is (same `conid` head, last
  argument, equal arity, term or type position), the spine column, greedy
  fill for frames with no other arguments, one line per frame otherwise,
  and the leaf measured with its closing run. The layout is not reopened
  here.
- **The pinned outputs.** `crates/ken-elaborator/tests/kenfmt_same_head_spine.rs`
  and the r-layer rows hold the fixed vectors, including `sha256_length`.

## Deliverable

An amendment to the application paragraph of 31-lexical (and nowhere
else unless a cross-reference needs it): the spine as an exception to the
one-argument-per-line rule, stated in the spec's own words from the ruled
definition, with one short example.

## Acceptance

- **AC-1.** The conformance-validator checks every fixed vector in
  `kenfmt_same_head_spine.rs` against the amended text, and checks that
  an `ident`-headed chain and a mixed-arity chain still fall under the
  one-argument-per-line rule.
- **AC-2.** No code, test or catalog file changes.

## Stop conditions

- A pinned vector cannot be stated by any rule consistent with the ruling:
  stop to the Architect with the vector.

## Hard-stop inventory

§1a count 0.

Checks: 8 fired: idempotence and width cannot see this gap, since the
landed output is a fixed point within 96 columns; AC-1 compares the
amended text with the pinned output bytes.
