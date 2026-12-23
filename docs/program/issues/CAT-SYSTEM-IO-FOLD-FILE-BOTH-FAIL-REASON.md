---
id: CAT-SYSTEM-IO-FOLD-FILE-BOTH-FAIL-REASON
title: "When a file's read fails and its close then fails too, foldFile reports the close's error. Its contract says the read's"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [CAT-SYSTEM-IO-FILE-UNREADABLE-REASON, CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE]
blocks: []
github: null
origin: "Adversary evt_238vcebcnn4x3 (3425488f6 hunt), reproduced by the Steward 2026-12-22. Clients: tac, wc and every tool that folds a file. Steward-framed 2026-12-22."
---

# foldFile keeps the read's error when the close fails too

## Objective

`foldFile` gives `FileUnreadable reason` with the read's error whenever the
read failed, whether or not the close fails after it.

## Fixed inputs (main `3425488f6`)

Interpreter, `d` a directory and `f` a readable file. The last column makes
only that file's close fail, with `strace -f -P <path> -e trace=close -e
inject=close:error=EACCES` (`/workspaces/ken/tmp/fold-both-fail/`):

| Program | Close succeeds | Close fails |
|---|---|---|
| `fold_file_bytes.ken`, `d` | `ResourceHostIO IsDirectory` | `ReleaseFailed PermissionDenied` |
| `tac.ken`, `d` | `Is a directory` | `Permission denied` |
| `wc.ken`, `d` | `Is a directory` | `Permission denied` |
| `fold_file_bytes.ken`, `f` | `folded` | `ReleaseFailed PermissionDenied` |

- **Contract.** `Capability/System/IO.ken.md`: "When both the body and the
  release fail, the body's error is the reason." The next sentence says the
  bodies only return `ResourceBodyOk`, and the two cannot both hold.
- **Cause.** `file_fold_open` and `file_fold_body` wrap every outcome in
  `ResourceBodyOk`. Settlement then sees a successful body, returns
  `ResourceBracketReleaseError` and drops the outcome. The law
  `file_fold_body_and_release_error_unreadable` is true of an arm that
  `foldFile` never reaches.
- **Limit.** `resource_settle_result_for` is private, so a package law cannot
  name it.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

The two bodies in `IO.ken.md`, their law and the prose above. No public type
or signature changes, and no tool changes.

## Acceptance

- **AC-1.** Both bodies give `ResourceBodyErr reason` for `FileUnreadable
  reason` and `ResourceBodyOk` otherwise, through one function that both call.
  A proved law states each case. Restoring `ResourceBodyOk` for the unreadable
  case reddens it.
- **AC-2.** The handoff gives the table rerun: the first three rows report the
  read's error in both columns, and the last row is unchanged. This run is
  evidence for the handoff, not a CI test.
- **AC-3.** The existing `foldFile`, `tac` and `wc` tests pass unchanged. CI is
  green.

## Stop

Hand back if a tool's output changes when the close succeeds.

Checks: 7 fired: reran the report's three programs and its readable-file case
here, with the results above; tools with their own read loops also return
`ResourceBodyOk` and were not run. 8 fired: a law over `file_fold_bracket`
alone passes today, so AC-1 is stated on the bodies. 4 fired: a scratch client
law could not even name the bracket types without imports, and
`Resource.ken.md` records that the settlement helper is private.
