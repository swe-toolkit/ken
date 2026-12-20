---
id: APP-COREUTILS-ENV-LONE-DASH-AND-ENOTDIR
title: "examples/env claims GNU behavior for a lone - and for a PATH search ending on ENOTDIR, and differs from GNU env 9.7 on both. Stop options at -, honor a - after the options or after --, and report the last search error kind"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary finding evt_4nk4v0pj10wbf on APP-COREUTILS-ENV 45d32120d. Steward re-measured GNU env 9.7 here 2026-12-20. Ergo lane, ahead of the cycle 2 depth turn. Steward-framed 2026-12-20."
---

# APP-COREUTILS-ENV-LONE-DASH-AND-ENOTDIR

## Objective

`examples/env/env.ken.md` says that it reads options as GNU `env` does and that
127 means COMMAND was not found. Two measured inputs contradict both claims.
Make the tool match GNU on both rather than listing them as divergences: each
is a few lines of the tool's own parse and search, with no catalog change.

## Fixed inputs

Measured at main 93c739181 against GNU coreutils `env` 9.7, `LC_ALL=C`.

| args | GNU stderr, exit | Ken at 93c739181 |
|---|---|---|
| `- -i` | `env: '-i': No such file or directory`, 127 | empty, 0 |
| `- -` | `env: '-': No such file or directory`, 127 | empty, 0 |
| `- -u PATH` | `env: '-u': No such file or directory`, 127 | empty, 0 |
| `-- -` | empty environment, 0 | `'-'` not found, 127 |
| `/etc/passwd/x` | `env: '/etc/passwd/x': Not a directory`, 126 | not found, 127 |
| `-i PATH=/etc/passwd foo` | `env: 'foo': Not a directory`, 126 | not found, 127 |
| `-i PATH=/etc/passwd:/nonexist foo` | `env: 'foo': No such file or directory`, 127 | matches |

- **Options.** GNU's option loop stops at a lone `-`, as at the first
  operand. After the loop, a lone `-` at the next position turns on `-i` and is
  consumed. That position is reached both when the loop stops at `-` and after
  `--`. Ken's parse at `env.ken.md:141` keeps parsing after `-`, and the `--`
  arm at `:146` never checks for a following `-`.
- **Search error.** glibc `execvp` moves on after ENOTDIR as after ENOENT. When
  the search ends, it reports EACCES if any EACCES was seen, and otherwise the
  last error. A final ENOTDIR gives 126 `Not a directory`. `spawn_cause` at
  `:530` maps `IOError.NotDirectory` to `NotThere`, which always prints `No
  such file or directory` and exits 127.

## Scope

`examples/env/env.ken.md` (code, prose, and the exit-code list) and
`crates/ken-cli/tests/cat_coreutils_env.rs`. No catalog, spec, or other example
change. ESTALE, ENODEV and ETIMEDOUT arrive as `IOError.Other` and cannot be
told apart; they are out of scope.

## Acceptance

- **AC-1.** Every row of the table above matches GNU's stderr and exit code
  through `ken run`, as new rows in the existing GNU-parity test.
- **AC-2.** These mutations must each redden a named row:
  - restoring the `:141` keep-parsing arm reddens `- -i`;
  - dropping the post-`--` check reddens `-- -`;
  - mapping `NotDirectory` back to `NotThere` reddens
    `-i PATH=/etc/passwd foo`.
- **AC-3.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if the spawn delivers ENOTDIR as a case other than
`IOError.NotDirectory`, or if an existing GNU-parity row changes outcome.
