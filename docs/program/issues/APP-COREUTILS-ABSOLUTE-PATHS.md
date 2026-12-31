---
id: APP-COREUTILS-ABSOLUTE-PATHS
title: "The coreutils tools take absolute paths, `..` and links that lead anywhere, as GNU's do"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-RUN-AS-ROOT, RT-FS-ABSOLUTE-PATHS, RT-FS-TRANSFERS-IN-ORDER, RT-FS-NAMES-FROM-AN-OPEN-FOLDER]
blocks: [APP-COREUTILS-CP-AND-INSTALL-READ-PIPES-AND-DEVICES]
github: null
origin: "Operator 2026-12-30: \"Being able to open absolute paths is a requirement for the language to be fit for its purpose.\" Steward-framed the same day. L3b."
---

# The coreutils tools and the whole file system

## Objective

Every coreutils tool in `examples/` that takes a file name declares the root `/` and
answers as GNU for any path. The entry "Only paths under the working directory"
leaves each page.

## Settled inputs

- **`RT-FS-ABSOLUTE-PATHS`** gives the names; here only headers, pages and rows
  change. A tool that takes no file name keeps its header.
- **Tools that walk a tree and change it** (`chown`, `chgrp`, `chmod`, `cp`, `rm`,
  `mv`, `install`) come after `RT-FS-NAMES-FROM-AN-OPEN-FOLDER`. With the whole file
  system as root, a swapped link could lead them anywhere.
- **Other differences rest on the old rule:** `ln -sf TEXT g`, `ls` for `..` and for
  links that lead out, `realpath`, `pwd -L`, `mktemp` without `TMPDIR`, `env` and
  `timeout` for a `PATH` entry. Each is looked at again.

## Acceptance

- **AC-1.** For each tool one row with an absolute operand, one with `..` and one
  with a link that leads out of the start folder, recorded from GNU 9.7.
- **AC-2.** Each page loses the entry, and what else the old rule had caused.
- **AC-3.** `--preserve-root` of `chown`, `chgrp`, `chmod` and `rm` refuses `/` with
  GNU's words. The row plays it on a made-up root or refuses before the first change;
  no test may run a changing tool on the real `/`.
- **AC-4.** The other rows stay as they are. CI is green.

**Rules for every command:** absolute operands in tests lie in the test's own folder,
each resolved and checked before the command runs (`agent/COORDINATION.md` §12).

## Stop

- A changing tool in a test could reach a path outside the test's folder.

Hand off the tools that only read first; the others are a second candidate.

## Added at the kick (2026-12-31)

- **`cat` is done:** `RT-FS-TRANSFERS-IN-ORDER` gave it the root `/`. Its header is
  the model, with the rights that each tool has today.
- **Pipes and terminals by name:** a tool that reads its operand from front to back
  takes `readNextChunk`, and "a named pipe as an operand is refused" leaves its page,
  with one row for a named pipe. A tool that needs positions keeps its reading; its
  page says what a pipe gives.
- **`cp --parents /tmp/f to`** makes `to/tmp/f`, as GNU does: the leading slashes go
  (`name_from_target`, and the ways that `side_after` looks at). Second candidate.
- **Shared code** goes into the catalog module that the tools already share.
