---
id: CAT-SYSTEM-IO-FILE-UNREADABLE-REASON
title: "foldFile's FileUnreadable carries the host ResourceError, so whole-file tools print GNU's `tool: NAME: reason`"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [CAT-SYSTEM-IO-WHOLE-FILE-READ]
blocks: []
github: null
origin: "Architect design ruling evt_12g26bgrnf1qc (2026-12-20) on the Steward consult evt_7fz1h2kt6260e. L3 Foundation successor to CAT-SYSTEM-IO-WHOLE-FILE-READ. Steward-framed 2026-12-20."
---

# FileUnreadable carries a reason

## Objective

`FileUnreadable` in `System.IO` carries the prelude's `ResourceError`, the
type `readRange` already fails with (`ReadRangeError ResourceError`). Every
host failure `foldFile` meets reaches the caller with its reason, and the
whole-file tools tac and wc print GNU's `tool: NAME: reason` instead of
`cannot read file: NAME`.

## Settled inputs (Architect `evt_12g26bgrnf1qc`)

- **Release.** Kick from current origin/main after CAT-SYSTEM-IO-WHOLE-FILE-READ
  `4b6b7a446` lands. Do not build on the unlanded candidate.
- **The type.** `ResourceError`; no new type. `IOError`, `FileError` and
  `SystemError` are rejected: 10 of `ResourceError`'s 12 constructors carry no
  `IOError`. A new sum type is rejected: it carries nothing the caller lacks.
- **The contract.** The ruling's `FileFold`, `file_fold_opened`,
  `file_fold_ended` and `file_fold_bracket` text is the contract (written
  against `4b6b7a446`, not elaborated; check the spellings):
  - an open failure `MkFileError _ _ cause` becomes
    `FileUnreadable (ResourceError.ResourceHostIO cause)`;
  - `ReadRangeFailed e` and `ReadRangeStepFailed e` become `FileUnreadable e`;
  - a bracket body or release error `e` becomes `FileUnreadable e`; when both
    fail, the body's error is reported.
- **Brackets.** The body-error type changes from `Unit` to `ResourceError` in
  `withResource` in `foldFile` and `withBuffer` in `file_fold_open`. The
  `withBuffer` arm becomes `Err e ↦ FileUnreadable state e`.
- **Rendering stays out of `IO`.** tac and wc each render the reason locally,
  as base64, sha256sum and ls do. A shared renderer is not in scope.

## Acceptance criteria

- **AC-1.** Each `*_unreadable` law states the exact error it carries, and a
  new law states that the open arm gives
  `FileUnreadable state (ResourceError.ResourceHostIO cause)`. Fail-closed is
  unchanged: `FileFolded` arises only from `ReadRangeEof`. `ken check` passes.
- **AC-2.** Every consumer of `FileUnreadable` is migrated. At `4b6b7a446`
  these are `IO.ken.md`, `crates/ken-cli/tests/cat_system_io_fold_file.rs`,
  `crates/ken-cli/tests/fixtures/fold_file_bytes.ken`, `examples/tac/tac.ken`
  and `examples/wc/wc.ken`. Re-run the grep over every source root at the
  kick base.
- **AC-3.** tac and wc on a missing file print GNU's message (coreutils 9.7,
  `LC_ALL=C`) and exit 1, pinned by a named row each. Mutating
  `file_fold_opened` to drop the cause (any fixed constructor) reddens those
  rows; restore byte-identically.
- **AC-4.** Read-set rows for any new test; CI green.

## Stop conditions

- `FileFolded` becomes reachable from anything but `ReadRangeEof`.
- A consumer needs a constructor outside `ResourceError` to report its failure.
- Any change outside `System.IO`, its tests and fixtures, tac and wc.

Checks: 4 fired: the Architect named `ResourceBodyErr` (modules.rs:454),
`data ResourceError` (prelude.rs:2305) and `data FileError` (prelude.rs:1154)
on main. 3 fired: the consumer list is the Architect's grep at `4b6b7a446`;
AC-2 re-runs it at the kick base.

## Evidence

The `ReleaseFailed` renderer arm is reviewed, not pinned (Architect
`evt_187yjskrn01ba`). No CLI row can provoke a release failure on the CI
host, and a checked law cannot name the prelude-private
`ResourceTraceIdentity` that the constructor carries. Review of the arm, not
a test, is the evidence that it renders the carried IOError's reason.
