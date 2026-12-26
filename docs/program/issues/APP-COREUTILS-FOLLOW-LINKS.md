---
id: APP-COREUTILS-FOLLOW-LINKS
title: "Twenty-four tools print 'Capability denied' for a file named through a symbolic link that stays in the directory. Ken can follow such a link now, and only wc and test ask for it. Let the others ask too"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-SYMLINK-LANE, APP-COREUTILS-SHUF]
blocks: []
github: null
origin: "Architect evt_1mfdnh1xf8jz2, review of APP-COREUTILS-SHUF: a change to the tools as a group. Successor of RT-SYMLINK-LANE. Steward-framed 2026-12-25."
---

# The tools follow a link that stays inside the directory

## Objective

A tool that GNU lets read a file through a symbolic link does so in Ken too, when
the link's target lies under the working directory.

## Fixed inputs

- **How.** `program capabilities FS APartial FollowWithinScope` asks for it.
  `wc` and `test` do. A link that leaves the directory is still refused.
- **What it does not change.** An operation on an entry itself (create, remove,
  rename, `file_metadata`) never follows its last component.
- **These read FILE and refuse a link today:** `base32`, `base64`, `cat`,
  `cksum`, `comm`, `csplit`, `cut`, `expand`, `fold`, `join`, `nl`, `od`,
  `paste`, `sha256sum`, `shuf`, `sort`, `split`, `sum`, `tac`, `tail`, `tsort`,
  `unexpand`, `uniq`. `head` gets the word in APP-COREUTILS-HEAD-DROP-IN.
- **`ls LINK`** lists the directory that the link leads to, in GNU.
- **`tee LINK`, and the output files of `uniq`, `shuf`, `split` and `csplit`:** GNU
  writes through the link. What Ken does with the word is not measured.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- Each tool above declares the word, if with it the tool matches GNU for a link
  given as FILE, a path through a link to a directory, a dangling link and a link
  to itself.
- Its text and its divergence list say what holds now: only a link that leaves
  the directory is refused.
- For an output through a link, either GNU's result or the refusal of today.
  Never an output that replaces the link or lands elsewhere without a message.

`mv`, `rm`, `mkdir`, `du` and `stat` are out of scope: they act on the link itself.

## Acceptance

- **AC-1.** Each changed tool has rows for the four links and for one that leaves
  the directory. Expected bytes are recorded from GNU 9.7; no test runs GNU.
- **AC-2.** Each tool that writes has a row for an output name that is a link. It
  checks the link, its target and the message.
- **AC-3.** Mutation: take the word out of one tool; its rows redden. CI is green.

## Stop

- A tool must follow a link for one operand and not for another, and the word
  gives it no way to choose. Leave that tool out and name it.

Checks: 3 fired: the list comes from every `program capabilities` line under
`examples/`; tools without a FILE operand are left out. 8 fired: a refusal and a
followed link give different output for the same row.
