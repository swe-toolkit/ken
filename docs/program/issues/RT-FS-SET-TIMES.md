---
id: RT-FS-SET-TIMES
title: "A Ken program can read the times of a file and cannot set them: touch cannot be written, and no copy can keep its times"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-FS-CREATE-PRIVATE-ENTRY]
blocks: [APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES, APP-COREUTILS-TOUCH, RT-FS-CHANGE-MODE-OF-THE-ROOT, RT-FS-CHANGE-OWNER, RT-HOST-ACCOUNT-NAMES]
github: null
origin: "Operator 2026-12-18: coreutils cycle, filesystem slot. touch is the most used tool of that slot that no host operation can serve. Steward-framed 2026-12-28. L3."
---

# Set the times of a file

## Objective

A Ken program sets the access time and the modification time of an entry, in
`ken run` and natively, with the same answers and the same errors.

## Fixed inputs

- **What exists.** `file_metadata` reports both times as `Option Instant`, in
  nanoseconds (`crates/ken-host/src/lib.rs:313`, `:315`; spec 38, fields 8 and 10).
  Neither the prelude, `ken-host` nor spec 38 has an operation that sets one.
- **Who needs it:** `touch`, the tool after `mktemp` in the filesystem slot. Later
  `cp -p` and `install -p` can use it too.
- **For each time there are three wishes:** leave it, set it to a given `Instant`, or
  set it to now. "Now" is not the same as a given time that a program read from the
  clock: Linux lets a user who may write the file but does not own it set both times
  to now, and refuses that user any other time.
- **The model to follow:** `RT-FS-MAKE-A-LINK`, with the list of places that the
  compiler does not point out, and `change_mode`, which acts on an entry in the same
  way.
- `RT-FS-CREATE-PRIVATE-ENTRY` adds a host operation at the same places. This package
  builds on it, so that the two do not conflict.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling

AC-0 is ruled in `evt_5af6z6knr8v6g`: `set_times` and `set_entry_times` with
`FileTime.Unchanged`, `Now` and `At`, the write right, the root directory allowed.
The rows and mutations of its section 4 count as part of AC-1, AC-2 and AC-4.

## Acceptance

- **AC-0 (Architect), before code.** The form of the three wishes; the rights;
  whether the last name, if it is a symbolic link, is followed, as `change_mode`
  does, or changed itself, or both by choice (`touch -h`); an `Instant` before 1970
  and one that the file system cannot hold; the text for spec 38.
- **AC-1.** Rows in both lanes: each time set alone leaves the other as it was, to
  the nanosecond; both set to different values; `file_metadata` reads back what was
  set; one time before 1970.
- **AC-2.** Rows in both lanes for a directory, a symbolic link to a file, a missing
  name, a parent that leads out of the grant, and the root directory.
- **AC-3.** Setting to now gives a time not before a `CLOCK_REALTIME_COARSE` reading
  taken before the call and not after a `CLOCK_REALTIME` reading taken after it. The
  row looks also at the arguments of the system call: they hold `UTIME_NOW`, so the
  host's clock sets the time, not the program's. (Amended 2026-12-28: Linux stamps
  files from its coarse clock, so a time can lie up to 2 ms before an ordinary
  reading.)
- **AC-4.** Mutations, each red in its row: the two times are swapped; a time to be
  left is set to zero; the nanoseconds are dropped.
- **AC-5.** Text of spec 38 and seeds land with the code. The handoff names the
  tests that search for host operations and were run. CI is green.

## Stop

- It needs a new authority or a change to ADR 0017.

Checks: 3 fired: the prelude, `ken-host`, spec 38 and the catalog were searched for
an operation that sets a time. 4 fired: `touch` is not framed first, because this is
missing.
