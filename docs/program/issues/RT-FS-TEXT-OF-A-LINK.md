---
id: RT-FS-TEXT-OF-A-LINK
title: "A Ken program can see that a name is a symbolic link but cannot read where it points: realpath, readlink, stat %N and a copy of a link cannot be written"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-FS-CHANGE-MODE-OF-THE-ENTRY]
blocks: [APP-COREUTILS-REALPATH, RT-FS-MAKE-A-LINK]
github: null
origin: "Steward, framing APP-COREUTILS-REALPATH 2026-12-27 (coreutils cycle 13): no operation gives the text of a link."
---

# Read where a link points

Merged as `4107e6c0f03fc5348e5acd5443f413345087cc1f` (PR #6510).

## Objective

A Ken program reads the text of a symbolic link, in `ken run` and natively, with the
same answer and the same errors.

## Fixed inputs

- **What exists:** `file_metadata` describes the entry itself and answers
  `KSymlink`. `ken-host` has `readlink_at(parent, leaf)`, and its walk uses it to
  follow links. No operation in the prelude, the effect catalog or spec 38 gives the
  text to a program.
- **Who needs it:** `realpath` (framed, waits for this), `readlink`, and the stated
  divergences of three landed tools: `stat` on `%N`, `cp -r` on a link ("Ken cannot
  make a link" is the other half, and not part of this), and `ls` on a link that
  leads out of the working directory.
- **The model to follow:** `RT-FS-CHANGE-MODE-OF-THE-ENTRY`, the last operation that
  works on the entry and never follows its last name.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

`proc read_link (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError
Bytes) visits [FS]`, in `Capability.Filesystem.Authority`, as the ruling
`evt_720ca3t28jx3g` gives it with its code: the whole text of the link or an error,
never a part.

- It needs the right to metadata and no other, under either link policy.
- The last name is not followed, unless the operand ends in `/` or `/.`; then it is
  followed as for `file_metadata`.
- A name that is not a link gives `InvalidInput`.

## Acceptance

- **AC-0, ruled:** `evt_720ca3t28jx3g` (design, table of answers, places that the
  compiler will not point out, wording of spec 38) and `evt_6cpwe6y072pj9` (seeds).
- **AC-1.** Rows in both lanes: a link to a file, to a directory, to nothing, out of
  the working directory, an absolute one, one whose text has a newline and an octet
  that is not UTF-8, and one of 4,095 octets, which fails if it cannot be made; both
  policies, also for `l/`; the operand `.`; a file, a directory and a missing name
  in its place; `d/.` where `d` may be searched but not read; a name behind a
  directory that may not be searched. The rights are unit rows on the dispatcher in
  `ken-host`: metadata alone is accepted, every right but metadata is refused.
- **AC-2.** A link that is replaced between two reads gives the new text.
- **AC-3.** Mutations, each red in its row: the last name is followed; the text is
  cut at 255 octets; it is decoded as UTF-8; the suffix is ignored; the right is the
  one to read; `d/.` is opened for reading.
- **AC-4.** Text of spec 38 and seeds land with the code. The tests that section 7 of
  the ruling names are in the handoff. CI is green.

## Stop

- It needs a new authority or a change to ADR 0017.

Checks: 3 fired: the prelude, `ken-host`, spec 38, the catalog and `examples/` were
searched for a read of a link's text; only the host's own walk has one. 4 fired: the
frame of `realpath` first took this for granted, and the search showed that it is not
there.
