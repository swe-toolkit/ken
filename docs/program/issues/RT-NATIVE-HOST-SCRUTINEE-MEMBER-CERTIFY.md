---
id: RT-NATIVE-HOST-SCRUTINEE-MEMBER-CERTIFY
title: "A HostIO-answering closure argument is certified only when its member call is the host computation's tail: called as a host bind's scrutinee, the same call refuses with E0079 host_answer_member_not_performed. Pass the host spine to the two scrutinee-position call sites so the call is certified there, with the px10 self-recursive refusals unchanged"
status: merged
owner: verify
size: M
tier: T2
gate: architect
depends_on: []
blocks: [RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT]
github: null
origin: "Architect SUPERVISOR AC-0 ruling evt_7dhm1z5wwhs4x sections 4 and 7(A), section 4 replaced by the measured correction evt_11154yy606q4a: the frame's third stop condition fired and the work splits into this erasure extension, MEASURED in D0, and the bracket producer. Operator: L1b handles every Linux ABI node that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# A scrutinee-position member call certifies its closure argument

## Objective

A program that calls a HostIO-answering member directly as a host bind's
scrutinee, with a closure argument, native-builds with exec equal to
`ken run`. Shapes the px10 rows pin as refusals keep refusing on the same
lane.

## Settled inputs (main `69bef7be0`; erasure unchanged at `f4c2771cd`)

- **The refusal.** `refuse_uncertified_host_argument` fires from
  `lower_emitted_member_call` (`crates/ken-elaborator/src/erasure.rs:646`)
  when `arity.is_some() && !certified`. Only `lower_host_member_argument`
  certifies a closure argument, and it runs only when the caller passes
  the host spine.
- **The call sites.** `lower_emitted_member_call` is called from:
  - `performed_bind_call` (`:682`), passing `None`;
  - the host computational-match scrutinee (`:4573`), passing `None`;
  - the value computational-match scrutinee (`:4171`), passing `None`;
  - the host tail (`:4843`), the only site passing `Some(spine)`.
- **The ruled extension (P1, evt_11154yy606q4a).**
  - Give `performed_bind_call` a final parameter
    `spine: Option<&CheckedHostSpineV1>` and pass it to its
    `lower_emitted_member_call` call in place of `None`.
  - Its host caller (the Match arm of `lower_checked_host_computation`)
    passes `Some(spine)`. Its value caller (in
    `lower_body_term_with_plans`) passes `None`.
  - The `:4573` site certifies only in the classification trial. Hoist
    `let scrutinee_spine = if plans.performed_members.is_none()
    { Some(spine) } else { None };` before `let emitted_call` and pass it
    in place of `None` at `:4584`. In the real pass a data call there
    keeps HOSTIO's fail-closed refusal (c10's `go`).
  - `:4171` and `:4843` do not change.
  - The refusal's predicate, `refuse_performed_call_scrutinees` and the
    value route do not change.
- **Fixtures and D0.** `/workspaces/ken/.scratch/arch-sup-run/fx/` holds
  `v1_nobracket.ken` and the px10 copies. The runner is `run2.sh`,
  per-row outputs are in `o2-<mode>-<fixture>/`, and the D0 diff is at
  `/workspaces/ken/.scratch/architect-rulings/supervisor-d0/`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The P1 edits in erasure, one row pair, the px10 and erasure unit rows by
name, and the line_service example below. No kernel, surface, spec or
catalog change, and no change to which self-recursive shapes refuse. The
supervisor sentinel stays on its current line: P1 leaves it unchanged,
so it cannot accept this WP.

## Acceptance

- **AC-1.** `v1_nobracket` (run_actions called directly as main's host
  bind scrutinee, `next : Int → Int → HostIO`, fuel `Suc Zero`) lands as
  a row. It builds, exec rc equals run rc 0, and stdout is `action` on
  both. Its base twin refuses with `host_answer_member_not_performed` at
  formal parameter 5.
- **AC-2 (mutations, all measured).**
  - M1: certify at `:4573` unconditionally. c10 on empty input breaks
    parity (native trap token on stderr).
  - M2: never certify at `:4573`. v1 gives the base twin's refusal.
  - M3: drop only the `performed_bind_call` spine. The D0 left this one
    PREDICTED (v1 refuses R4 formal 5 in the real pass); measure it and
    name the row and assertion that fire.
  - Restore each byte-identically.
- **AC-3.** px10 p10, p5 and p7 still refuse on
  `performed_call_scrutinee_not_direct`; p2 and p8 still build with
  exec = run. `erasure/performed_call_scrutinee_tests.rs` passes by name.
  The four refusal-lane pins stay unchanged by name:
  `rt_native_hostio_answer_member.rs:127` (c10, both inputs) and `:145`
  (g1), `rt_native_nonroot_hostio_effect_answer.rs:285` (h6) and
  `linux_abi_exit_supervisor.rs:391`.
- **AC-4 (line_service).** Restructure
  `examples/line_service/line_service.ken` so that `run_actions` recurses
  in the answer continuation, as `line-wrap-control.ken` does, instead
  of inside the `with_socket_accept` bracket (`:291`). Its interpreter
  output and its peer-visible exchange do not change. Its native build
  either gives exec = run or
  refuses at a later measured first error, and its sentinel moves to
  that outcome in the same commit.
- **AC-5.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- P1 changes the outcome of any px10 row.
- `v1_nobracket`'s base twin does not refuse at formal parameter 5 on
  the landed base.
- The line_service restructure changes its interpreter output or its
  peer-visible exchange, for example by using the accepted Stream after
  its release. In that case, keep the original example, land P1 without
  AC-4, and report the measurement to the Steward.

Checks: 8 fired. The supervisor sentinel shows the same line with and
without P1 (Architect section 4), so acceptance rests on `v1_nobracket`
and the two mutations, not on the sentinel. 7 fired. The ruling re-ran
P1 on v0, v2, v3, the px10 rows and line-wrap; AC-3 keeps the px10 rows
by name.
