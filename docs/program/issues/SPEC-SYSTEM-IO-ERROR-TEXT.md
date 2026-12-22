---
id: SPEC-SYSTEM-IO-ERROR-TEXT
title: "Every coreutils tool copies its own IOError-to-message table, and all of them print Unrecognized error for a full disk. Contract one checked function that gives the C library's text"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-07-11: an idiom seen a second time belongs in the language's own support; 2026-12-18: the coreutils cycle. Spec lane runway after SPEC-DATA-TEXT-PERCENT-TEMPLATE. The clients are the tools that print `NAME: REASON`; their migration is the cycle 5 depth slot. Steward-framed 2026-12-22."
---

# The text of a host error

## Objective

Contract one total function from `IOError` to the bytes that glibc's
`strerror` gives in the C locale, with a `Completion laws` list, in one
checked package.

## Fixed inputs (main `77d9926fa`)

- **Copies.** `base64`, `expand`, `ls`, `mkdir` and `sha256sum` each hold the
  same thirteen-arm table. `sum` and `tsort` hold shorter ones that lose the
  reason. `base32`, `numfmt`, `sort`, `unexpand` and `du` add more copies in
  routed or reviewed candidates.
- **The lost reason.** Each full copy ends in
  `IOError.Other _ ↦ "Unrecognized error"`. The payload is the host's errno: a
  write to `/dev/full` gives `Other 28` (measured), where GNU tools print `No
  space left on device`. `mkdir` records this as a divergence.
- **Named causes.** The copies agree on: `No such file or directory`, `Not a
  directory`, `Permission denied`, `Broken pipe`, `Interrupted system call`,
  `File exists`, `Invalid argument`, `Is a directory`, `Directory not empty`,
  `Operation not supported`. `CapabilityDenied` and `Revoked` have no errno;
  the copies print `Capability denied` and `Capability revoked`.
- **Neighbour.** `Capability.Filesystem.Errors` prints constructor names such
  as `NotFound`. It is a different function for a different reader.

The author measures the errno table on this machine. If a fixed input is false
on the landed base, stop and report the mismatch.

## Scope

- One chapter in `spec/50-stdlib/`, one package, one seed under
  `conformance/stdlib/`, and one test with its own read-set fragment
  `scripts/ci-read-sets.d/<test-stem>.tsv`.
- Out: `ResourceError`, message layout, locales, and moving any tool onto the
  function.

## Acceptance

- **AC-0 (Architect).** Rules the home, the name, which errno values have
  their own text, what an unlisted, zero or negative value gives, and the law
  list. It covers at least:
  - **Agreement:** each named cause has the text of the errno it stands for,
    so `NotFound` and `Other 2` print the same bytes.
  - **Printable:** the text is never empty and holds no LF.
- **AC-1.** The chapter states the function and every law by public type, and
  the package proves the laws. CV and Architect review, then a Decision.
- **AC-2.** The seed and the test carry every named cause and at least errno
  5, 24, 28, 30, 36 and 40, compared with recorded `strerror` text. Two
  mutants, each shown red and then restored: giving every `Other` one fixed
  text reddens errno 28, and swapping the texts of `NotDirectory` and
  `IsDirectory` reddens both rows.

## Stop

Hand back if a law needs a new primitive or a kernel change, or if the host
does not pass its errno through `Other` unchanged for some operation.

Checks: 3 fired: grepped `catalog/` and `examples/` on main and on four
candidate branches for the table; the copies are listed above. 4 fired: a Ken
probe read `Other 28` from a failed flush. 8 fired: a function that names
every cause but drops the errno still passes the named rows, so errno 28 is
the row that rejects it.
