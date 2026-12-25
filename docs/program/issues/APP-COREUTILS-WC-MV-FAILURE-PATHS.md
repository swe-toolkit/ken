---
id: APP-COREUTILS-WC-MV-FAILURE-PATHS
title: "wc prints no counts and no total when reading its list of names fails, and mv names the source where GNU names the destination for six causes of a failed rename"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WC-DROP-IN, APP-COREUTILS-MV]
blocks: []
github: null
origin: "Adversary evt_2jqskm7fvz4e2 on 479f46808 and cc2e568f8. GNU coreutils 9.7 measured again by the Steward, 2026-12-24. L3b; parity of landed tools, operator 2026-12-18. Steward-framed 2026-12-24."
---

# Two failure paths of wc and mv match GNU

## Objective

`wc` counts the names it has read when its list of names fails, and prints the
total that was asked for. `mv` names the destination for the causes where GNU
does. Land it on one branch with `APP-COREUTILS-SHELL-QUOTE-ADOPTION`, which
edits `mv` too.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**`wc`.** `d` is a directory. Every row exits 1.

| command | stdout | stderr |
|---|---|---|
| `wc --files0-from=d --total=always` | `0 0 0 total` | `wc: d: read error: Is a directory` |
| `wc --files0-from=d --total=only` | `0 0 0` | the same |
| `wc --files0-from=- --total=always < d` | `0 0 0 total` | `wc: -: read error: Is a directory` |
| names `a`, `b` on standard input, then a failed read | both counts and the total | the read error |
| a regular file F whose read fails (EIO) | nothing | `wc: cannot read file names from 'F'` |

`names_from` in `examples/wc/wc.ken.md` returns the message without the names,
and `wc_settled` ends the run on it. The two landed rows for an unreadable list
use the default total, where GNU prints none either.

**`mv`.** When the rename fails with ENOSPC, EDQUOT, EMLINK, EEXIST, ETXTBSY,
EISDIR or ENOTEMPTY, GNU prints `cannot overwrite 'DEST': REASON`, for a file, a
directory and a destination that does not exist yet. For EIO, EACCES, EBUSY and
EROFS it prints `cannot move 'SRC' to 'DEST': REASON`. `rename_problem` in
`examples/mv/mv.ken.md` uses the first form for ENOTEMPTY only.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Each `wc` row a test can reach without fault injection is a row; a
  terminal that hangs up serves the fourth. A proof or a direct call of the
  function covers the last.
- **AC-2.** The choice between the two `mv` messages is a function of the
  reason, with a law for each of the eleven causes above. One row reaches the
  new form through a real rename if the test host can produce one.
- **AC-3.** Mutations: drop the names again; swap the two forms for one cause.
  Each reddens a named row or proof. CI is green.

## Stop

The names read before a failure cannot be kept without a new catalog function.
Reached for a named list of more than 10 MiB whose later read fails, and ruled
(2026-12-24): state that divergence here, with a row for a later read of a small
list. `CAT-SYSTEM-IO-FOLD-STDIN` removes it.

Checks: 8 fired: `--total=always` separates the defect from the default, which
the landed rows cannot. 4 fired: each `mv` cause was injected into GNU `mv` here.
