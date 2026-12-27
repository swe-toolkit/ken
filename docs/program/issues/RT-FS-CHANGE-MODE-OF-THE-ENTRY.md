---
id: RT-FS-CHANGE-MODE-OF-THE-ENTRY
title: "A program that may follow links cannot change a mode without following one: change_mode goes through the last link, so another process can redirect chmod -R by swapping a link in after the tool looked"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [APP-COREUTILS-CHMOD, APP-COREUTILS-CP]
blocks: []
github: null
origin: "ergo-implementer evt_6qt6w5p21v06c, APP-COREUTILS-CHMOD. Steward-framed 2026-12-25."
---

# A mode change that never follows the last link

## Objective

A program whose `FS` declaration ends in `FollowWithinScope` can change the mode of
the entry that a path names, and is refused when that entry is a link. `chmod -R`
uses it for everything it finds in a tree.

## Fixed inputs

- `change_mode` follows the last link under `FollowWithinScope` and refuses it under
  `NoFollow` (`38-ffi-io.md`, the paragraphs on the final symlink). The policy is
  fixed for the whole program, so a program cannot choose per call.
- `chmod` needs both: `chmod 644 l` changes what `l` leads to, and `chmod -R` must
  leave links alone. It looks at each entry with `file_metadata` first; another
  process with write permission on the directory can swap a link in after the look.
  The change stays inside the working directory.
- The host already opens the entry without following it and checks the held
  descriptor before it changes the mode (`fs_change_mode`, once in
  `crates/ken-host/src/abi_v1.rs` and once in `crates/ken-interp/src/eval.rs`).
  `remove_file` and `rename_file` already act on the entry itself
  (`LastLinkV1::Entry`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** One new operation, or a choice on the existing
  one; and which error a link gives. The rule must be readable in the type or the
  name at the call. The spec sentence goes to the spec enclave.
- **AC-1.** In both lanes and under both policies, the new form changes a file and a
  directory, and refuses a link to either. The target's mode is unchanged. A link
  earlier in the path is still treated by the policy.
- **AC-2.** `chmod -R` uses it for every entry below its operands. A row puts a link
  in the place of an entry after the look, without timing (a test host or a fixed
  point in the walk), and the target keeps its mode. Going back to `change_mode`
  turns the row red.
- **AC-3.** The text of `chmod` no longer states the limit. `chmod 644 l` still
  changes what `l` leads to. `cp` uses the new form for the files and directories it
  has made. CI is green.
- **AC-4.** `chmod MODE d/.` and `chmod -R MODE d/.`, with a `d` that may not be
  searched, do what GNU does: `cannot access 'd/.': Permission denied`, exit 1, and
  the mode of `d` stays. Today the tool changes it and exits 0
  (`/workspaces/ken/tmp/adversary-scratch/chmod-closed-dot/run.sh`). If the host
  cannot tell `d/.` from `d`, the page states the difference with a row of its own.

## Stop

- The repair changes what `change_mode` does for the programs that use it today.

Checks: 3 fired: the callers are `tree_mirror`, which runs under `NoFollow`, `cp`,
which sets the mode of what it has just made, and `chmod`, the one that walks. 2
fired: each lane has its own `fs_change_mode`, in `ken-host/src/abi_v1.rs`
and `ken-interp/src/eval.rs`.
