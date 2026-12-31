---
id: RT-FS-NAMES-FROM-AN-OPEN-FOLDER
title: "A walk through a tree goes from open folders, so nobody can lead it elsewhere by putting a link in a folder's place"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-RUN-AS-ROOT]
blocks: [APP-COREUTILS-ABSOLUTE-PATHS]
github: null
origin: "Architect 2026-12-30, evt_3wq4e61484z5g, asked by the Steward after the operator allowed the coreutils tools to run as root. Steward-framed the same day. L3b."
---

# Names from an open folder

## Objective

Once a walk has opened its operand, it follows no link below it, unless the user
asked for that with `-L`. `chown -R`, `chgrp -R` and `chmod -R` go that way, then
`cp -r`.

## Fixed inputs (Architect, `evt_3wq4e61484z5g`)

The walk was stopped in the middle, a folder of the tree was replaced by a link to
`other/`, and the walk went on. All of it stays under the working folder.

| Command, folder replaced | Ken, in `other/` | GNU 9.7, in `other/` |
|---|---|---|
| `chmod -Rv 755 d`, the one it is in | 54 files changed, exit 0 | none |
| `chown -Rv`, `chgrp -Rv`, the one it is in | 51 files got the call, exit 0 | none |
| `cp -rv d e`, source, not yet entered | all 3 files copied | the link itself |
| `cp -rv d e`, the new folder, same names there | 60 files overwritten | none |
| `cp -rv d e`, the new folder, `other/` empty | 61 files made | 51 made |
| `rm -rv d`, the one it is in | none, `Capability denied` | none |

- **Why:** the four tools declare `FollowWithinScope`, and the host resolves every
  whole name again. `rm` and `mv` declare the default, which refuses a link on the
  way.
- **What it means for root:** started in `/`, `chown -R ann home/ann` can be led by
  `ann` to `etc`. Until this package lands, only a sentence on the page stands
  against it.

## Deliverable

1. **The form, ruled first (AC-0).** The Architect names two:
   - a bracket that opens a folder and gives its body a narrower capability, rooted
     there, which follows no link. The path operations then work as they are.
     `spec/60-security/62-authority.md` §3.2 says that no Ken operation narrows a
     capability, so the chapter changes first. The Architect leans to this form;
   - operations that take an open folder and a name in it. No rule changes, but there
     are about four of them for the first three tools and a dozen for `cp`.
2. **The text and seeds** by the Spec enclave, before the code.
3. **The host operation,** in `ken run` and natively.
4. **`chown`, `chgrp`, `chmod`** walk with it, and their pages lose the sentence.
   This is the first candidate.
5. **`cp -r`** is the second candidate.

**AC-0 is ruled** (`evt_qw0xgqc6zagb`): the bracket, one for each operand. The two
answers for `-L` and for `cp -l`, where a gap stays, are in the ruling.

## What AC-0 had to settle

A hard link or a rename between two such folders; `-H` and `-L`; what a use after the
bracket answers; how many folders are open at once in a deep tree; and that the
bracket never gives more than the capability it starts from.

## Acceptance

- **AC-1.** A row for each line of the table: the walk is stopped, the folder
  replaced, the walk goes on, and nothing in `other/` changes. It is red on the base.
- **AC-2.** The recorded rows of the four tools stay as they are.
- **AC-3.** A tree as deep as today's deepest row works within today's limit of open
  files.
- **AC-4.** An operation through the narrower capability is refused where the wider
  one is, with the right removed one at a time.
- **AC-5.** A native program with the new operation answers as `ken run`.

## Stop

- The form needs a kernel rule, an axiom or a new public way to make a capability.
- A name below the open folder is still resolved from the working folder.

`cp` overwrites a file that it finds in a folder it has just made, where GNU says
`File exists`. That is a separate small repair in
`APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES`.
