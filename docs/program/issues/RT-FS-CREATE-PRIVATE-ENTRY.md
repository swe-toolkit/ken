---
id: RT-FS-CREATE-PRIVATE-ENTRY
title: "A Ken program cannot make a file or a directory that only its owner can open: every new file starts as 0666 and every new directory as 0777, less the umask"
status: active
owner: ergo
size: S
tier: T1
gate: architect
depends_on: [RT-FS-MAKE-A-LINK]
blocks: [APP-COREUTILS-MKTEMP, RT-FS-SET-TIMES]
github: null
origin: "Steward 2026-12-28 (coreutils cycle; filesystem slot): mktemp needs it. The practical text tools that are left need GNU's source or bitwise integer operations. L3b, as the first half of mktemp."
---

# Make a private entry

## Objective

A Ken program makes a new file that has mode 0600 from its first moment, and a new
directory that has mode 0700, less the umask, in `ken run` and natively.

## Fixed inputs

- **What exists.** A write with `CreatePolicy.CreateNew` never replaces an entry.
  `ken-host` makes the file with mode 0666 less the umask
  (`crates/ken-host/src/lib.rs:430`, `:441`, `:479`), and a directory with 0777
  (`:788`). No operation takes another mode.
- **`change_mode` afterwards is not enough.** Between the two calls another user can
  open the file, and keeps the open file after the change.
- **Who needs it:** `mktemp`, the next tool of the filesystem slot. Later, a tool
  that writes a new file beside an old one, such as `sort -o` or `cp`, can use it
  too.
- **The model to follow:** `RT-FS-MAKE-A-LINK`, the last work of this kind, with the
  list of places that the compiler does not point out.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The form: another `CreatePolicy`, or a mode as
  an argument, and the same for a directory; the rights; the text for spec 38.
- **AC-1.** Rows in both lanes, for a file and for a directory: the mode with umask
  022, 0 and 0277; the file is written and read back through its handle.
- **AC-2.** Rows in both lanes: a name taken by a file, a directory and a dangling
  link gives `AlreadyExists` and changes nothing; a missing parent; a parent that
  leads out of the grant.
- **AC-3.** Mutations, each red in its row: the mode is 0666 or 0777; the entry is
  made with the wide mode and changed afterwards (the row looks at the arguments of
  the system call, not at the end state); an old entry is replaced.
- **AC-4.** Text of spec 38 and seeds land with the code. The handoff names the
  tests that search for host operations and were run. CI is green.

## Stop

- It needs a new authority or a change to ADR 0017.

Checks: 3 fired: `ken-host`, the prelude, spec 38 and the catalog were searched for a
creation mode. 4 fired: `mktemp` waits for this, and `random_bytes` is on main.
