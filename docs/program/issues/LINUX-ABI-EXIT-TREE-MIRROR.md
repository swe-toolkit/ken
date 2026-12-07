---
id: LINUX-ABI-EXIT-TREE-MIRROR
title: "The two exit programs exercise console, stream sockets, processes, readiness, signals and buffers, but no Ken program exercises the filesystem or mapping families. Build a tree-mirror program that walks, copies, publishes, prunes and syncs a directory tree under a scoped root, with its path policy and mirror plan proved, on the interpreter lane and then native"
status: merged
owner: foundation
size: L
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Operator 2026-12-04: \"yes, frame both test programs, include them in campaign scope; their satisfaction will be the program exit\", after \"Ideally we'd have coverage of all linux ABI capabilities supported by the compiler.\" docs/program/10-linux-abi-completion.md §6. Steward-filed per COORDINATION section 2."
---

# A Ken tree mirror under a scoped root

## Objective

`examples/tree_mirror/` mirrors a source directory into a destination
directory, both under the program's scoped filesystem root, single
threaded, with no unsafe pointer in application Ken. A run:

- walks the source tree with directory batches and creates each missing
  destination directory;
- copies each file through a buffer with positioned reads and writes
  into a temporary name, sets its length and mode, syncs it, and renames
  it into place;
- copies at least one file through a file-backed mapping;
- removes destination files and directories absent from the source;
- appends one line per action to a manifest file and reports a summary
  on the console;
- refuses a path that leaves the root or crosses a symlink, without
  touching anything outside the root.

A checked proof states the path policy (every path the program opens
resolves inside the root, with no symlink followed) and the mirror plan
(after a successful run the destination holds the source's names,
contents and modes). The loop applies the proved plan, not a copy of it.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The surface is landed and native-tested.** Spec 38 §1.3.1 (typed FS
  API), §1.7 (positioned buffer I/O and `writeAll`), §1.9 (mappings),
  §1.14 (directory batches); `catalog/packages/Capability/Filesystem/`
  (`Authority`, `Errors`, `Path`) and `System/{Buffer,Mapping}`. Every
  `Fs*`, `Mapping*` and `Buffer*` host operation is `NativeTested`
  (`crates/ken-host/src/effect_v1.rs:303`). The label does not mean a
  whole program runs natively: the AC-0 (`evt_6jstdypc502y1`) measured a
  bracket-exit trap (N1; its D0 found it bracket-wide and positional), a
  non-scalar dynamic match refusal (N2), a
  pending-call route-edge refusal (N3), and a roster program that does
  not build within 1800 s (N4). N1-N3 are framed as
  RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH,
  RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS and
  RT-NATIVE-PENDING-CALL-ROUTE-EDGE. N4 is re-measured after both
  RT-NATIVE-BUILD-THAW-FIXTURE-COST increments land, and framed only if
  it persists. The candidate's own bytes refuse at an unsaturated
  recursive call (N5, `insert_directory rest`), framed as
  RT-NATIVE-PARTIAL-RECURSIVE-INVOCATION.
- **The pattern.** LINUX-ABI-EXIT-SUPERVISOR and
  LINUX-ABI-EXIT-NETWORK-SERVICE put the proved machine in a catalog
  package and the program in `examples/`, with interpreter-lane rows.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The program, its proof, a conformance seed, and rows. No host, runtime,
kernel or surface change, and no new operation.

## Acceptance

- **AC-0 (Architect, before code).** Rules the CLI, the proved
  properties, where proof and program live, the roster of host
  operations the rows must perform (at minimum every `Fs*` and
  `Mapping*` operation, `BufferAllocate`, `BufferFreeze`, `BufferThaw`,
  `ResourceRelease`, `ConsoleRead` or `ConsoleIsTerminal`, and
  `ConsoleWrite`), and how a row observes that each was performed
  without asserting facts about repository text.
- **AC-1.** The proof checks at zero trust: no `Axiom`, and
  `trusted_base()` unchanged as an identity set across the package load.
- **AC-2.** Interpreter-lane rows on a tree the test builds: a fresh
  mirror, an incremental mirror with an added, a changed and a removed
  entry, and a refused escape (a symlink and a `..` path) that leaves
  the outside untouched. Each row has a failing twin, for example a
  skipped rename, a missing prune or a followed symlink, that changes the
  observed tree.
- **AC-3.** The program native-builds and every AC-2 row runs the
  native artifact beside the interpreter with identical observations. If
  native refuses, a sentinel pins the first error, that error goes to its
  own repair WP, and the native arm moves to
  LINUX-ABI-EXIT-SERVICE-SUPERVISOR.
- **AC-4.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The program needs a new host operation, a runtime change, or an unsafe
  pointer in application Ken.
- The proof needs an `Axiom` or a kernel change.
- The loop cannot apply the proved plan without duplicating it.
