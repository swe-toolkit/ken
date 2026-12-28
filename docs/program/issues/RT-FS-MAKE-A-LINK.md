---
id: RT-FS-MAKE-A-LINK
title: "A Ken program can read a link but cannot make one: ln cannot be written, and cp -r leaves every link of the source out"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [RT-FS-TEXT-OF-A-LINK]
blocks: [APP-COREUTILS-LN, RT-FS-CREATE-PRIVATE-ENTRY]
github: null
origin: "Steward 2026-12-28 (coreutils cycle; filesystem slot): no operation makes a symbolic or a hard link. cp states it as a divergence. L3b, taken over from L3 as the first half of ln."
---

# Make a link

## Objective

A Ken program makes a symbolic link with a given text, and a second name for a file,
in `ken run` and natively, with the same answers and the same errors.

## Fixed inputs

- **What exists.** `read_link` gives the text of a link. `create_directory`,
  `rename_file` and a `CreateNew` write act on the last entry itself and never
  replace one that is there. Neither the prelude, the effect catalog, `ken-host` nor
  spec 38 has an operation that makes a link.
- **Who needs it:** `ln`, the next tool of the filesystem slot, and `cp -r`, which
  says "not copying symbolic link" and leaves the entry out.
- **The model to follow:** `RT-FS-TEXT-OF-A-LINK`, the last operation of this kind,
  with the places that the compiler does not point out (`evt_720ca3t28jx3g`).
- **The text of a link is data.** It may be absolute, lead out of the working
  directory, or name nothing. What Ken itself may reach does not change: its walk
  checks each link that it follows (spec 38, `FollowWithinScope`). Another program
  that follows the link is not bound by that, and the spec has to say so.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

Two operations, in `Capability.Filesystem.Authority`: one makes a symbolic link from
a text and a path; the other gives an existing entry a second name.

- Neither replaces an entry that is there: `AlreadyExists`, also over a link that
  leads nowhere.
- Both names of a hard link lie under the grant. If the first is a symbolic link,
  the link itself gets the second name, or the operation refuses: AC-0 decides.

## Acceptance

- **AC-0 (Architect), before code.** Names and types; the authority and the rights,
  and whether a link that may lead out of the grant needs more than creating a file
  does; the last name and a trailing `/` or `/.`; what a hard link does with a
  symbolic link, a directory and another file system; the text for spec 38.
- **AC-1.** Rows in both lanes for a symbolic link whose text is relative, absolute,
  out of the working directory, names nothing, has a newline and an octet that is
  not UTF-8, is empty, and has 4,095 and 4,096 octets. `read_link` gives back every
  text that was accepted.
- **AC-2.** Rows in both lanes for a hard link: both names show one content after a
  write through either, and removing one leaves the other. A directory is refused.
- **AC-3.** Rows in both lanes: a name that is taken by a file, a directory and a
  dangling link; a missing parent; a parent without write permission; a parent that
  leads out of the grant. Nothing is made in any of them.
- **AC-4.** Mutations, each red in its row: the text is decoded as UTF-8; an entry
  that is there is replaced; the parent is not checked against the grant; the right
  is the one to read.
- **AC-5.** Text of spec 38 and seeds land with the code. The handoff names the
  tests that search for host operations and were run. CI is green.

## Stop

- It needs a new authority or a change to ADR 0017.
- A program could reach a file outside its grant through a link that it made.

Checks: 3 fired: the prelude, `ken-host`, spec 38, the catalog and `examples/` were
searched for an operation that makes a link; the comment in `cp` says that there is
none. 4 fired: `ln` was not framed first, because this is missing.
