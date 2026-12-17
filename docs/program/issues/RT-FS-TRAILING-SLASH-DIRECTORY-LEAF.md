---
id: RT-FS-TRAILING-SLASH-DIRECTORY-LEAF
title: "Both scoped-capability path splitters drop empty and \".\" components, so a trailing slash on a regular file opens the file (od one/ and wc one/ succeed where POSIX gives ENOTDIR) and a write or create target x/ can resolve to a regular file x. Keep the directory constraint a trailing slash or trailing \".\" places on the leaf, in both lanes"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_6g34cc9nyem1q on APP-COREUTILS-OD e08228c17: a wrong success reproduced through od.ken and wc.ken; Steward confirmed both splitters at main b9e276154 and filed the product repair. L1 runtime lane, Linux ABI program. Steward-framed, 2026-12-17."
---

# A trailing slash requires a directory leaf

## Objective

When a scoped-capability path target ends in `/` or in a `.` component, its
leaf must be a directory, in the interpreter and natively. A regular-file
leaf returns `IOError.NotDirectory`. A write, append or create through such
a target never opens or creates a regular file. Targets without that suffix
behave exactly as on the base.

## Settled inputs (main `b9e276154`; Adversary measurement `evt_6g34cc9nyem1q`)

- **Measured** (interpreter lane, a scratch directory holding a regular
  file `one`): `ken run examples/od/od.ken -- -t x1 one/` and `... one/.`
  dump the file and exit 0, and `wc one/` prints `1 0 1 one/`. GNU `od`
  and `cat` report "Not a directory" and exit 1.
- **The rule.** ADR 0017 §4 (`docs/adr/0017-scoped-capability-tcb-posture.md`,
  line 198): resolve component by component, "never by string
  concatenation/normalization". POSIX path resolution: a trailing slash on
  a non-directory is `ENOTDIR`. `IOError.NotDirectory` already exists
  (`spec/30-surface/30-intrinsic-ledger.md:230`).
- **The interpreter splitter.** `fs_target_components`
  (`crates/ken-interp/src/eval.rs:5290`) skips empty and `.` components.
  The walk (`eval.rs:3890-3920`) then opens the last component with
  `HostOpenRequest::Read` or `ReadWrite`, never `ReadDirectory`.
- **The native splitter.** `components` (`crates/ken-host/src/abi_v1.rs:631`)
  skips the same components. `parent` (`:664`) then hands the bare leaf to
  `create_missing_file` and the open paths.
- **Not in scope.** The grant-root suffix walk (`ken-host/src/lib.rs:886`)
  resolves a root, which is a directory by construction. Within-root `..`
  stays refused as `ScopeEscape`. That refusal fails closed, and this WP
  does not change it.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The two splitters, and the leaf-open choice at each walk that consumes
them. Carry a "directory required" fact from the splitter to the leaf open
rather than re-parsing the string. Add the rows below. A `.` or empty
component in the middle of a path is unchanged.

## Acceptance

- **AC-1, read.** In both lanes, a read of `one/` and of `one/.`, where
  `one` is a regular file, returns `NotDirectory`. A read of `d/` and
  `d/.`, where `d` is a directory, takes the base path's directory
  behaviour. A read of `one` is unchanged.
- **AC-2, write and create.** In both lanes, a write, append and
  create-new of `x/` returns an error. It creates no regular file `x`,
  and an existing regular file `x` stays byte-unchanged. The error is
  `NotDirectory` when `x` is a regular file, and the host's refusal
  otherwise. Record the byte state of the scope directory before and after
  each row.
- **AC-3, mutation.** Restore the skip of a trailing empty component in
  each splitter in turn. The AC-1 `one/` row and the AC-2 `x/` row of that
  lane must go red. Then restore the code.
- CI green.

## Stop conditions

- Spec 38 states that path targets are normalized, or that a trailing
  slash is ignored. Stop and report the line. The behavioural contract
  then belongs to the Spec enclave.
- The repair needs a change to the capability grant, to the wire request
  shape, or to `ken-host`'s `open_at` signature.

Checks: 2 fired: the fan-in is two splitters, `fs_target_components`
(interpreter, two call sites at `eval.rs:5530`, `:5569`) and
`abi_v1.rs:631` (native, through `parent`); the third splitter,
`lib.rs:886`, resolves only grant roots. 4 fired: `IOError.NotDirectory`
exists in the ledger, and the host maps `NotADirectory` to it
(`effect_v1.rs:5523`).
