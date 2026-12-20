---
id: LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE
title: "ken fmt accepts a layout as canonical that the CI splay gate rejects. Make the formatter's fixed point and the capstone splay detector agree"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Found by the CAT-DATA-TEXT-UNEXPAND ring at afd58e78e (Steward ruling evt_31m2rcmky8nef worked around it with a proof split). Research advisory evt_20vhrcf5v9bb on the indent-vs-opener oracle. L1b language. Steward-framed, 2026-12-20."
---

# Formatter fixed point versus the splay gate

## Objective

Every layout `ken fmt --check` accepts as canonical passes
`balanced_corpus_rejects_the_known_over_width_splay_shape`
(`crates/ken-elaborator/tests/cat_kenfmt_c_capstone.rs:54`). Today an
author can format a package, pass `ken fmt --check`, and still fail CI,
with no layout the formatter will produce that the gate accepts.

## Settled inputs

- **Reproducer.** `catalog/packages/Data/Text/Unexpand.ken.md` at
  `afd58e78e`, fence 8 (`unexpand_single_blank`, pre-split). `ken fmt
  --check` passes it unchanged. The detector reports "missing +2
  continuation indentation inside parenthesized group" on 10 lines.
  The first group:

  ```
      (λnonblank.trans (List UInt8) (l5_emissions all tab_size c l b following) (after_held
        all
        tab_size
        following
        next) (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))) reached (cong
        (List UInt8)
        (List UInt8)
  ```

  The arguments of `(cong` sit at the indentation of the enclosing
  line, not +2 from it. The formatter hangs the last argument's opener
  at line end and continues at the outer indentation.
- **Which side moves is a design call.** The Architect rules whether the
  formatter changes its hanging layout or the detector exempts this
  shape. Research evt_20vhrcf5v9bb recommends keying any exemption on
  closing-run paren matching, not on head and arity.
- **Both gates are catalog-wide.** `canonical_live_corpus_is_a_fixed_point`
  (:13) reformats every catalog `.ken.md` and rosetta `.ken`. A
  formatter change that moves any landed file reddens it, and that file
  is reformatted in the same candidate.

## Acceptance

- **AC-0.** Architect ruling on which side moves, posted in the WP
  thread, before any code.
- **AC-1.** The fence-8 reproducer above, checked in as a test fixture,
  passes both `ken fmt --check` and the splay detector. Before the fix it
  fails the detector.
- **AC-2.** `cat_kenfmt_c_capstone` is green on the candidate. Every
  catalog file the change reformats is in the same candidate.

## Stop

Hand back if satisfying both gates needs a change to the
over-width rule the detector exists to enforce.
