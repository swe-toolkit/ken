---
id: APP-COREUTILS-ERROR-TEXT-ADOPTION
title: "Seventeen coreutils tools copy their own IOError text, and a full disk prints Unrecognized error. Move them onto Capability.System.ErrorText and delete the copies"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-SYSTEM-IO-ERROR-TEXT, RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND, APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE, APP-COREUTILS-UNEXPAND, APP-COREUTILS-TEE, APP-COREUTILS-DU]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 5, depth slot; 2026-07-11: an idiom seen twice belongs in the language's own support. Client of SPEC-SYSTEM-IO-ERROR-TEXT. Steward-framed 2026-12-22."
---

# One source for the text of a host error

## Objective

Every tool that prints a host error's reason gets it from
`Capability.System.ErrorText`, so `sort /tmp/x > /dev/full` says `No space left
on device`, as GNU does.

## Fixed inputs (main `0adf1564d`; `ErrorText` at `7ee239026`)

- **A full table:** `ls`, `expand`, `numfmt`, `sort`, `base32`, `base64`,
  `sha256sum`, `mkdir`, `tac`, `wc`, and `unexpand`, `tee` and `du` on their
  candidate branches. Each ends in `IOError.Other _`, printed as `Unrecognized
  error`; `tee` maps errno 28 alone.
- **An errno table of three:** `env` and `timeout` map 7, 8 and 26.
- **A shorter table:** `sum` and `tsort`, which print `read error` or an
  unexplained failure for the rest.
- `io_error_text` and `errno_text` agree with every text the copies share.
- **Native cost.** The Architect measured (`evt_5megyjq42csbj`) that the table
  takes a native build of a trivial program from about 16 s to 41 to 65 s.
- `EPERM` reaches Ken as `PermissionDenied`, so that one text still differs
  from GNU's. It stays a stated divergence.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- Each tool imports the function and deletes its table. A tool keeps its own
  layout, its own exit codes, and its own words for a `ResourceError` that
  carries no host error.
- A `reason` wrapper that only forwards is deleted too.
- Divergence notes that the change makes false are deleted.

## Acceptance

- **AC-1.** No tool holds a private text for a named `IOError` cause or for an
  errno. The handoff gives the search used and its hits.
- **AC-2.** `sort`, `ls` and `base64` print GNU's reason for a write to
  `/dev/full` and for a name of 256 octets, which gives `ENAMETOOLONG`, an
  errno with no named cause: `File name too long`. `env` and `timeout` print
  GNU's reason for `ELOOP`. (Amended 2026-12-22: Ken's host refuses a symbolic
  link before the kernel can return `ELOOP` to the first three, so there the
  text stays `Capability denied`, a stated divergence.)
- **AC-3.** Each tool's landed test passes, and a changed expected text is
  listed with GNU's output beside it.
- **AC-4.** The native build time of a small client that reports a missing
  file's reason is given before and after, on the same machine. CI is green.
  (Amended 2026-12-22: no tool builds natively on the base, `evt_4ymb89pm5r9mc`.)
- **Mutation.** Restoring one tool's `Other _` arm reddens its
  256-octet row.

## Stop

- A tool's native build is refused with the package and was accepted without
  it.
- A tool needs a text the package does not give.

Checks: 3 fired: grepped `examples/` for the texts, on main and in the three
candidate branches; the seventeen files are listed above. 8 fired: a tool that
imports the package but keeps its `Other _` arm passes every named row, so AC-2
uses an errno with no name.
