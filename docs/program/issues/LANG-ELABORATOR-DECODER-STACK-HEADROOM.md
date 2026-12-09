---
id: LANG-ELABORATOR-DECODER-STACK-HEADROOM
title: "The checked-core body decoder's recursive frame is about 33.7 KB at opt-level 0, so rt_bracket_normalized_regions already needs 97.4% of the 2 MiB default stack on main and any arm added to decode_supported_body_term_after_tag overflows it. Outline the arm bodies so the recursive frame carries only dispatch state, and pin the margin"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL]
blocks: []
github: null
origin: "Architect IH-PAIR stack ruling evt_pjxxh29v3gq4 Steward item (a), on research advisory evt_23mfbpta6vj7g. Condition on main, not the IH-PAIR defect. Steward-framed."
---

# The body decoder keeps a stated stack margin

## Objective

`socket_brackets_pair_each_checked_acquisition_with_its_finalizer` in
`crates/ken-elaborator/tests/rt_bracket_normalized_regions.rs` passes with
a large stated margin under the default stack, so the next WP that adds an
arm to the checked-core body decoder does not overflow it.

## Fixed inputs

- **Measurement** (research `evt_23mfbpta6vj7g`, on `177e2b0bf`): the
  overflow path is the mutual recursion of `decode_supported_body_term`
  (768 B frame), `decode_supported_body_term_after_tag` (33,768 B) and
  `decode_supported_match_view` in `crates/ken-elaborator/src/checked_core.rs`,
  about 46/45/11 frames deep. The minimum passing stack is 2,043,904 B, about
  53 KB below 2 MiB.
- **Cause:** test builds compile workspace crates at opt-level 0, so no
  lifetime markers are emitted and every arm's locals and temporaries occupy
  every activation's frame.
- **Ruling** (`evt_pjxxh29v3gq4`): the acceptance criterion is a minimum
  passing stack with a stated margin. A pass at 2 MiB is not evidence.
- **Steward choice among the ruled options:** outline the arm bodies. The
  `opt-level` override would change every seat's build and debuggability and
  hide the class rather than close it in code. The iterative spine rewrite is
  larger than this needs.
- **Base:** main after IH-PAIR lands, since both WPs edit `after_tag`.
  Re-measure on that base before changing anything.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

`crates/ken-elaborator/src/checked_core.rs`, the three recursive decoder
functions, plus one test site for the pin. Decoded output must not change.
Out of scope: `[profile.*]` changes, `RUST_MIN_STACK` or stack settings on
existing tests, and iterative decoding.

## Deliverable

Move each sizable arm body of `decode_supported_body_term_after_tag` into an
`#[inline(never)]` helper. Each helper keeps that arm's locals and its `?`
and `map_err` temporaries. The recursive call itself stays in `after_tag`,
or is otherwise kept off a helper frame as in the Architect's fallback in
`evt_pjxxh29v3gq4`. Apply the same treatment to `decode_supported_match_view`
if its frame is material. Then add one stack pin, stated under
`stated-stacks` act 3, that runs this workload at a fixed stack below the
default.

## Acceptance

- **A1, headroom.** On one host and one build, bisect the named test's
  minimum passing stack in 4 KiB steps, on base and on the candidate.
  `RUST_MIN_STACK` is a measuring instrument only. Pass: the candidate's
  minimum is at most 1,048,576 B, which leaves at least half of the default.
  Report the stack-probe frame sizes of the three functions and of each new
  helper on both trees.
- **A2, pin bites.** The act-3 pin states its number and derivation. A
  spawned child, if any, runs with `env_remove("RUST_MIN_STACK")`. The pin
  passes on the candidate. Show it red when one large arm is inlined back
  into `after_tag`, then restore that arm.
- **A3, no behavior change.** `rt_bracket_normalized_regions` and the
  ken-elaborator test binaries that exercise the checked-core body view
  (name them) pass unchanged. Do not run a full-crate or workspace suite.

## Stop condition

Hand back with the measured frame sizes if outlining every arm still leaves
the minimum passing stack above 1,048,576 B. Hand back the same way if the
depth, not the frames, turns out to dominate. The Architect then rules
between iterative decoding and a different margin.
