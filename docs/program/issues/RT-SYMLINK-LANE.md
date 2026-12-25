---
id: RT-SYMLINK-LANE
title: "cat LINK, wc LINK and ls LINKDIR fail with Capability denied even when the link stays inside the granted directory. ADR 0017's FollowWithinScope policy has no native code, and nothing ever grants it. Let a program follow a link that stays in scope"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-FS-HOLD-WITHOUT-READ-OPEN]
blocks: []
github: null
origin: "ABI-R1 (2026-07-26) found that the native host never branches on SymlinkPolicy. Operator 2026-12-18: coreutils tools are also a search for weaknesses in the language or compiler; every landed file tool states this divergence. Reframed as a product repair by the Steward 2026-12-22."
---

# Follow a symbolic link that stays inside the grant

## Objective

A Ken program can open a file or directory through a symbolic link whose
target lies under its granted root. A link that leaves the root is still
refused. The interpreter and native code agree.

## Fixed inputs (main `84386576a`)

Measured with `ken run` in a directory that holds `f`, `d/g`,
`in_scope -> f`, `dirlink -> d`:

| command | Ken | GNU |
|---|---|---|
| `wc in_scope` | `Capability denied`, exit 1 | counts `f` |
| `tail in_scope` | `cannot read file`, exit 1 | prints `f` |
| `ls dirlink` | `Capability denied`, exit 2 | lists `d` |

- **The policy is decided.** ADR 0017 §4.4: under `NoFollow` a link gives
  `SymlinkDenied`; under `FollowWithinScope` it is resolved and checked again
  to lie beneath the root, or it gives `ScopeEscape`. `NoFollow` is the
  default.
- **The interpreter follows on one path of two.** `fs_resolve`
  (`crates/ken-interp/src/eval.rs:3895`) serves the whole-file operations. It
  follows a relative target through held directory handles, stops at 40 links,
  and refuses an absolute target or a `..` above the root. The resource open
  (`eval.rs:5714`), which `withFile`, `withDirectory` and so every tool above
  use, has its own walk and refuses every link under either policy.
- **Native code has none.** `walk` (`crates/ken-host/src/abi_v1.rs:762`)
  calls `reject_symlink` for every earlier component and takes no policy.
- **Nobody grants it.** The production grants of a file capability
  (`eval.rs:3700`, `abi_v1.rs:1462`) pass `NoFollow`.
- `examples/tree_mirror` and the Unix socket rules (spec 38 §1.13) depend on
  the refusal.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0 is ruled** (`evt_40wwth4ncgt61`); build from it. The header word
`FollowWithinScope` asks to follow. One resolver in `ken-host` serves both
executors and `CaptureHost`. An operation on the entry itself (create, remove,
rename, `file_metadata`) never follows its last component, under either policy.
The four questions it answers were:

1. **Who chooses?** `cat` follows a link and `du` must not, so one choice for
   the whole grant may be too coarse. The candidates are the program's
   capability declaration, the open call, or a capability the program narrows.
2. **What does `file_metadata` do** on a final link under the following
   policy? GNU tools need both answers.
3. **One walk or two?** The default is one resolver in `ken-host` that both
   executors call for both kinds of operation. There are three walks today.
4. **Does `rename_file` move a link itself?** POSIX `rename` does. Today both
   lanes refuse a link as source and as destination
   (`abi_v1.rs:761`, `eval.rs:4160`), and `ken-verify` pins it in
   `fs_rename_source_symlink_scenario` and
   `fs_rename_destination_symlink_scenario`. Spec 38 does not say. The client is
   `examples/mv`, which states the refusal as a divergence.

Then the host, both executors, spec 38, the seeds, and `examples/wc` as the
first client.

## Acceptance

- **AC-1.** `wc in_scope` and `wc dirlink/g` equal GNU in `ken run`. A small
  program that reads both files and opens `dirlink` as a directory gives the
  same answer in `ken run` and in a native build. `wc` itself makes no native
  claim.
- **AC-2.** These are refused in both, with no byte of an outside file read. An
  absolute target, a relative target that climbs above the root and a chain
  whose last link leaves give `ScopeEscape`. A cycle, or more than 40 links,
  gives the host's own `ELOOP`.
- **AC-3.** A program that does not ask to follow is refused exactly as today
  for every operation that would follow a link. `tree_mirror`, `du` and the
  socket rows pass unchanged. The five `ken-verify` scenarios on a link change
  as section 4 of the ruling says.
- **AC-4.** The rows of the ruling's section 6 pass in both lanes, and the two
  resolver faults it confirms (`..` in a link's text applied too early, its
  trailing `/` dropped) are reproduced and then repaired.
- **Mutation.** Dropping the check on `..` above the root reddens AC-2's
  second row and leaves AC-1 green. The six mutants of the ruling's section 6
  each redden a named row.

## Stop

- The following policy becomes the default for a program that did not ask.
- A path is checked as text and then opened again by name.
- The repair needs authority outside the granted root.

Out of scope: `..` written in an operand, absolute operands, and creating or
reading a link's text, and `mv` moving a link as GNU does.

Checks: 2 fired: three walks reach an open, one native and two in the
interpreter, and only `fs_resolve` can follow. 6 fired: grepped `crates/` for
`FollowWithinScope`; outside tests it appears only in the type, the
attenuation window and the interpreter's walk, never in a grant. 8 fired: a
refusal of every link also passes AC-2, so AC-1 must hold on the same build.
