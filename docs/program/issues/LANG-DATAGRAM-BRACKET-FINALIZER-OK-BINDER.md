---
id: LANG-DATAGRAM-BRACKET-FINALIZER-OK-BINDER
title: "datagram_probe native-build refuses E0084 at idle_events: the bracket-region pass finds a finalizer whose resource operand does not resolve to an acquire Ok arm binder. Make the normalized datagram body pass the region check, or show the refusal is right and name the source repair"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-CONVOY-DEPENDENT-MOTIVE-BODY-VIEW]
blocks: []
github: null
origin: "Steward runway for L1b after LANG-CONVOY (Architect APPROVE dec_6qf3y05vp6jxs); known refusal from language-leader evt_2ffbv0vmgy1wc. Steward-filed per COORDINATION section 2."
---

# The datagram probe's finalizer passes the bracket-region check

## Objective

`examples/datagram_probe` native-builds past E0084 at `idle_events`
and reports its next first error, or exits equal to `ken run`.

## Settled inputs (anchors re-checked at release)

- **The refusal.** It was measured on the LANG-CONVOY R1/R2 checkpoint,
  not yet on the landed R3 tip. `decl:native-program::idle_events`
  refuses with E0084: "finalizer operand lacks its acquire Ok binder"
  (`compiler_driver/bracket_regions.rs` near :245). The full path is
  in `/workspaces/ken/tmp/language-convoy-r12.RLVn2k/a2.err`.
- **The check.** `finalizer` requires the third
  `PrivateBracketRelease` operand to be a `Var` whose binder path
  equals the `resource_binder_path` of an `OkArm` found by `ok_arm`
  (near :180-208). This is the linearity boundary for bracket regions:
  any repair must keep it fail-closed.

## Scope

The bracket-region pass, or the normalization step that produces this
shape, with rows. No kernel, surface or trusted-base change.

**AC-0 ruled** (Architect `evt_31pedby21x65x`, measured on `2f5285800`).
The binder is the `Completed` method of the `Nonblocking` Elim in
`with_socket_accept_nonblocking`. Normalization and the example are
correct, and the repair is in the bracket recognizer. A response of type
`Result E (Nonblocking (Resource K))` delivers along `[Ok, Completed]`.
The two non-delivering arms, `Err` and `Ok`→`WouldBlock`, hold no
finalizer. The recognizer keys on checked ids, and
`PrivateNetAcceptNonblocking` joins the acquire list. Both halves ride
this WP on the Language ring (Steward `evt_41amke2m96p5h`):

- **A, the collector.** `bracket_regions.rs`.
- **B, the static region builder.** `build_bracket_static_regions` in
  `ken-runtime`. Its `body_entry` is the `Completed` arm, and
  `WouldBlock` is treated like `acquire_error`.

Shape 1 stays byte-identical.

## Acceptance

- **AC-0 (D0, Architect, before code).** On the CONVOY landing,
  re-measure the first refusal at main. Report the binder that the
  finalizer's `Var` resolves to: its path, its type, and the term
  that introduces it. Also report the nearest `OkArm` path. The
  Architect then rules whether the region pass must accept this
  binding form, and with what boundary, or whether the refusal is
  correct and the fix lies in normalization or in the probe's source.
- **AC-1.** datagram_probe as a row moves past E0084 at `idle_events`,
  and its next first error is named. Reverting the repair brings
  E0084 back; restore it byte-identically. A finalizer whose operand
  is bound by anything other than an acquire Ok arm still refuses.
  Per the ruling, AC-1 also requires:
  - a shape-1 control (blocking `with_socket_accept`) whose regions and
    markers are byte-identical before and after;
  - a finalizer in the `WouldBlock` arm that refuses;
  - a `Completed` binder of a `Nonblocking` match that does not
    scrutinize the acquire's Ok binder, which is not a region key.
- **AC-2.** Each touched package target passes by name. Every new test
  file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop conditions

- The first refusal at main is not E0084 at `idle_events`: report it
  and stop.
- The repair needs a kernel, surface or runtime representation change.
- The delivering path needs to be deeper than `[Ok, Completed]`.
- `Err` or `WouldBlock` does not normalize to a direct `Ret`.
- Any shape-1 region or marker changes.

Checks: 5 fired: the refusal is carried as prior evidence only, so
AC-0 re-measures it on the landed base before any ruling. 8 fired: the
AC-1 negative row keeps the non-Ok-arm finalizer refusal.
