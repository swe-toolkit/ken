---
id: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER
title: "Once past the IH primitive spine, datagram_probe native-build refuses with E0074 at the checked runtime match census: three List.Cons methods carry fewer leading lambdas than the classifier requires. Find why and make the census accept the lawful shape"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-IH-PRIMITIVE-SPINE]
blocks: []
github: null
origin: "Next boundary reported by LANG-DATAGRAM-IH-PRIMITIVE-SPINE AC-0 and AC-1 (language-implementer, AC-1 report evt_1nnc4f5d91sq1); Architect ruled it a successor WP (evt_370j49r36y0zy). Steward-framed 2026-12-16."
---

# The datagram probe's List.Cons methods pass the runtime match census

## Objective

Make `datagram_probe` native-build get past the checked computational IH
runtime match census for `main`, `send_stream_replies` and
`server_datagrams`. Then report the next boundary.

## Settled inputs

- **Measured boundary.** On the IH-PRIMITIVE-SPINE candidate, the first
  E0074 on `datagram_probe` is
  `checked computational IH authoritative runtime match census` for
  `main` (53 s of the 360 s watchdog). The AC-0 survey had already found
  that the census fails with `MissingBinder` at `List.Cons`, which expects
  3 binders:

  | body | stops at binder position |
  |---|---|
  | `main` (`datagram_probe.ken:1986`) | 2 |
  | `send_stream_replies` (:610) | 1 |
  | `server_datagrams` (:475) | 1 |

- **The refusal site.** `checked_match_uses_computational_recursive_hypothesis`
  (`crates/ken-elaborator/src/checked_core.rs`, near :1783). For a
  branch whose constructor has IH binders, it requires exactly
  `argument_count + ih_binder_count` leading `Lambda` nodes on the method
  and refuses at the first non-`Lambda`. The caller is
  `checked_computational_ih_templates`, through
  `checked_runtime_match_census` (`compiler_driver.rs`, near :2416).
- **Shared predicate.** The doc comment says checked-plan production and
  erasure both call this exact predicate. Erasure maps the same error at
  `erasure.rs`, near :9090. A repair must keep the plan and erasure
  classifying every match identically.
- **Source shape.** `server_datagrams` matches
  `Cons (Reply peer frame) rest`, which is a nested constructor pattern
  in the head position. Nobody has yet measured whether that pattern
  causes the short lambda chain.

## AC-0 (measure, then Architect rules)

- **What is there instead.** For each of the three bodies, name the
  checked node at the failing position: its `CheckedCoreBodyTerm`
  variant, and where the remaining binders went. For example, they may
  sit under a nested match, a `Let` or a `Cast`, or be eta-reduced.
- **Who produced it.** Name the producer: the match compiler, the
  decoder, or `normalize_runtime_body`. Say whether the kernel term has
  the full binder chain that the checked view lacks.
- **Siblings.** Count every runtime match in the probe and in the
  shape-1 control (`rt_bracket_region_net.ken`) whose method has the
  same shape, including any that pass today because the constructor
  has no IH binder.
- **Ruling.** The Architect rules the repair from this measurement.

Use at most two bounded runs with log-only markers, restored byte for
byte. AC-0 may run read-only on the exact IH-PRIMITIVE-SPINE tip before
that WP lands. Make no repair before the ruling.

## AC-1

- **Gets past the census.** `datagram_probe` native-build gets past the
  census for all three bodies within the 360 s watchdog, and the next
  boundary is reported.
- **Controls unchanged.** The shape-1 control and one completing input
  produce byte-identical IH slot and call seeds, and identical census
  results, before and after.
- **The pin.** A named test with a nested-pattern `Cons` method
  (the AC-0 shape) reddens at the census arm when the repair is
  reverted. A second row shows that an IH the method actually reads
  still classifies as used. This guards against a repair that accepts
  the shape by skipping it.

## Stop

Hand back if:
- the checked view is wrong rather than the classifier's reading of it
  (that is a checked-core producer question for the Architect);
- the repair would change canonical declaration bytes or a checked Ω
  plan of any existing declaration;
- the repair would change the kernel or the TCB.

Checks: 2 fired: the guard is the leading-lambda count in a predicate
that plan production and erasure share. Its fan-in is every runtime
match with an IH-bearing constructor in both callers, and the AC requires
them to stay identical. 4 fired: the obligation is written in the code's
vocabulary (`MissingBinder { constructor, position, binders }` at
`checked_core.rs` :1783; 3 binders for `List.Cons`). 8 fired: getting
past the census would also happen if the census were skipped, so AC-1
adds an IH-used row alongside the revert pin.
