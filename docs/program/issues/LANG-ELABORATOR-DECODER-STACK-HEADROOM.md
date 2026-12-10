---
id: LANG-ELABORATOR-DECODER-STACK-HEADROOM
title: "The checked-core body decoder's recursive frame is about 33.7 KB at opt-level 0, so rt_bracket_normalized_regions already needs 97.4% of the 2 MiB default stack on main and any arm added to decode_supported_body_term_after_tag overflows it. Outline the arm bodies so the recursive frame carries only dispatch state, and pin the margin"
status: merged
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

## Amendment (Architect `evt_5xhy9zwh3gd3s`, 2026-12-10)

The end-to-end 1 MiB gate cannot tell base from candidate: both abort in
`parse_atom_expr_base` before any decoding, and above that the end-to-end
minimum is set by `omega_erasure::visit` during package emission. A1 and
A2 therefore measure the decoder in isolation, on the normalized host
package (`compiler_driver.rs:2965`) that erasure actually decodes, not the
stored pre-normalization package.

**Symptom inventory 1:** end-to-end stack gate measured stages outside the
owned component; keyed on the whole-pipeline minimum. **§1a count**
(DECODER-STACK-HEADROOM, headroom measurement): 1.

## Scope

`crates/ken-elaborator/src/checked_core.rs`, the three recursive decoder
functions, plus one unit-test pin in its `#[cfg(test)]` module. One extra
edit is admitted: a `#[cfg(test)]` field `normalized_host_view` on
`NativeProgramPreparationV1` in `compiler_driver.rs`, retaining the
normalized package and body-view selection, with a test-only accessor.
Production layout is unchanged. Decoded output must not change. Out of
scope: `[profile.*]` changes, `RUST_MIN_STACK` or stack settings on
existing tests, and iterative decoding.

## Deliverable

Move each sizable arm body of `decode_supported_body_term_after_tag` into an
`#[inline(never)]` helper. Each helper keeps that arm's locals and its `?`
and `map_err` temporaries. The recursive call itself stays in `after_tag`,
or is otherwise kept off a helper frame as in the Architect's fallback in
`evt_pjxxh29v3gq4`. Apply the same treatment to `decode_supported_match_view`
if its frame is material. Then add the A2 pin, stated under `stated-stacks`.

## Acceptance

- **A1, isolated headroom.** Bisect, in 4 KiB steps, the stack of a scoped
  thread that decodes the retained normalized body view, on base and on
  the candidate, same host and build. Base gets only the retention and
  the pin cherry-picked, with no decoder change. Pass: base minimum above
  1,048,576 B, and candidate minimum at most 786,432 B (768 KiB). Report
  the frame sizes of the three functions and each new helper on both
  trees. Informational only: the end-to-end caller stack at entry to
  `checked_core_declaration_body_view` under the A3 test, and the
  end-to-end minimum as a residual.
- **A2, pin bites.** The pin re-execs the named unit test as a child with
  `env_remove("RUST_MIN_STACK")`. The child decodes on a thread named
  `decoder-headroom-pin` with `Builder::stack_size(1_048_576)` and asserts
  the view equals the preparing thread's. The derivation names the
  measured candidate and base minimums. A red counts only when the child's
  stderr names `decoder-headroom-pin` as the overflowing thread. Show red
  on base and on the candidate with one large arm re-inlined, then restore
  that arm byte-identically.
- **A3, no behavior change.** `rt_bracket_normalized_regions` and the
  ken-elaborator test binaries that exercise the checked-core body view
  (name them) pass unchanged. Do not run a full-crate or workspace suite.

## Stop condition

Hand back with the measured frame sizes if outlining every arm still leaves
the isolated minimum above 786,432 B (768 KiB). Hand back the same way if
the depth, not the frames, turns out to dominate. The Architect then rules
between iterative decoding and a different margin.

## Closure

Landed `c77f2884d` against A1-A3 as amended. **Residual (MEASURED, not
closed by this node):** the end-to-end row
`socket_brackets_pair_each_checked_acquisition_with_its_finalizer` still
needs about 1.95 MiB (fails at 1,982,464 B, passes at 1,998,848 B, on
`c77f2884d`), set by `omega_erasure::visit` and `parse_atom_expr_base`,
which this node does not touch. A frame added in either stage can overflow
that row at the 2 MiB default; no pin names those stages.
