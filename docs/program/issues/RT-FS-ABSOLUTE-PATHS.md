---
id: RT-FS-ABSOLUTE-PATHS
title: "A program that declares the whole file system opens an absolute path, a relative one from the folder it was started in, and a link with an absolute text"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [APP-COREUTILS-ABSOLUTE-PATHS, RT-FS-TRANSFERS-IN-ORDER]
github: null
origin: "Operator 2026-12-30: \"Being able to open absolute paths is a requirement for the language to be fit for its purpose. Do we lack a defined capability for that?\" Steward-measured and framed the same day. L1."
---

# Absolute paths

## Objective

A program that declares `/` as its file system root names files as every program on
Linux does: `/etc/hosts`, `notes.txt` and `../notes.txt` from the folder it was
started in, and a link whose text is absolute. A program that declares less reaches
no more than today.

## Fixed inputs (measured 2026-12-30, compiler of `91d11e502`)

The authority exists: a header may name an absolute root (`33` §3.2.1). `cat` with
only its header changed, started in `D`, programs in
`/workspaces/ken/tmp/stw-abs.gazw/`:

| Operand | root `/` | header of today (the start folder) |
|---|---|---|
| `etc/hostname` | printed | not run |
| `/etc/hostname` | `Capability denied` | `Capability denied` |
| `here.txt`, a file in `D` | `No such file or directory` | printed |
| `D/here.txt` without its first `/` | printed | not run |
| `/D/here.txt` | not run | `Capability denied` |
| a link in `D` to `/etc/hostname`, by its whole name | `Capability denied` | `Capability denied` |

So three rules of naming are missing, not a permission:

1. An absolute operand is refused under every root (`38` §1.12, ADR 0017 §3).
2. A relative name always starts at the root. There is no start folder beside it.
3. An absolute link text is refused under every root.

- **A precedent:** the path of a Unix socket is absolute already, and has to lie
  beneath the root (`38` §1.13).
- **The start folder** is known to the host, which opens it once at the start, and to
  the program as text (`process_working_directory`).

If a fixed input is false on the landed base, stop and report the mismatch.

## AC-0: ruled (`evt_6ymmxxdm252yv`)

- **The new rule holds for the root `/` only,** decided once from the header's text.
  An absolute name starts at `/`, every other one at the start folder, which is held
  open from the start. `..` works in operands and in link texts, and `..` of `/` is
  `/`.
- **Every smaller root, also none written, stays closed as today.** A program without
  a written root keeps the start folder as its root.
- **A link on the proc file system** is followed by the host itself, so that
  `/dev/stdin` and the shell's `<(cmd)` lead to the right object. Reading a pipe
  by its name is `RT-FS-TRANSFERS-IN-ORDER` (`evt_3jtnpr30jrzkg`).
- **The child of a directory bracket** always reads names from its own root.
- **If the start folder cannot be held,** the program starts all the same; each name
  that needs it answers with that error.
- **The code** lives in `ken-host`, with its use in the interpreter and one line in
  `scope_meet`: `FsNames` in `FsScope`, and one splitter in place of two copies.

The ruling holds the text, nine seeds, the rows and the list of test files.

## Acceptance

- **AC-1.** Every line of the table under the root `/` gives what GNU `cat` gives, in
  `ken run` and natively. So do `../f`, `/`, `//etc/hostname`, `/..` and a chain of
  relative and absolute links, and `/dev/stdin` and `/dev/stdout` on a regular file,
  also one whose name is gone. On a pipe they open, and a transfer gives
  `Illegal seek`, as for a named pipe today.
- **AC-2.** Under a smaller root nothing outside it is opened: an absolute name, an
  absolute link text, `..` out of the root, and each of them behind the other.
- **AC-3.** Every path operation of the host follows the same rule, by one row for
  each: reading, writing, making, removing, renaming, linking, modes, times, owners,
  listing, starting a program.
- **AC-4.** The folder of the start is the one that was open at the start, also when
  it is renamed while the program runs.
- **AC-5.** All rows of today stay as they are, except in two test files that declare
  `/` and strip the first slash: `cat_rt_fs_metadata_owner_blocks_kind` and
  `cat_rt_host_eperm_identity`. They pass the whole name from now on.
- **AC-6.** A unit row compares the walk with the kernel on random trees.
- **Mutations:** the start folder replaced by the root; the check on an absolute text
  left out under a smaller root; `child` keeps the rule of `/`; the proc rule left
  out. CI is green.
- **Tests under `/`:** every operand is resolved first and lies in the test's own
  folder (`agent/COORDINATION.md` §12). `/` itself is only read.

## Steps

Text and seeds by the Spec enclave (`33` §3.2.1, `38` §1.12, ADR 0017), then one code
candidate that carries both. It and `RT-FS-NAMES-FROM-AN-OPEN-FOLDER` both change
`FsScope`; whoever lands second takes `child` as the meeting point.

## Stop

- A program would reach a file that its header does not show.
- The change needs a kernel rule.
- The walk under `/` differs from the kernel in an entry or an error, or a name has
  to be resolved twice.
