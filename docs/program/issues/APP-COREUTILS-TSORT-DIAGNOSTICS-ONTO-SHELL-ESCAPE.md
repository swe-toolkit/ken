---
id: APP-COREUTILS-TSORT-DIAGNOSTICS-ONTO-SHELL-ESCAPE
title: "tsort prints FILE raw in every diagnostic, where GNU 9.7 shell-quotes it. Quote it through Data.Text.ShellEscape"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5t8fmh46sknnb (tsort.ken:144 prints FILE raw in stderr). Same move as APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE for ls, sha256sum and sum. Steward measured GNU 9.7 here 2026-12-20. Steward-framed 2026-12-20."
---

# tsort diagnostics onto Data.Text.ShellEscape

## Objective

`examples/tsort` prints the FILE in every `tsort: FILE: ...` diagnostic
through `shell_escape_bytes`, as GNU 9.7 does. Loop members stay raw.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

| Input | stderr |
|---|---|
| missing `nope:x` | `tsort: 'nope:x': No such file or directory` |
| missing `nope` | `tsort: nope: No such file or directory` |
| `it's` holding `a b c` | `tsort: "it's": input contains an odd number of tokens` |
| `a:b` holding `a b` / `b a` | `tsort: 'a:b': input contains a loop:` then `tsort: a`, `tsort: b` |

If a fixed input is false on the landed base, stop and report the
mismatch.

## Scope

`examples/tsort/tsort.ken` (the `prefixed` site and every message that
uses it), a README sentence if one states the quoting rule, and
`crates/ken-cli/tests/cat_coreutils_tsort.rs`. A changed read set gets its
own `scripts/ci-read-sets.d/` fragment. No catalog, spec or runtime change.

## Acceptance

- **AC-1.** The suite gains one row per fixed input above. Existing rows
  stay green.
- **AC-2.** Restoring the raw `prefixed` reddens the `nope:x` and `a:b`
  rows while the `nope` row stays green. Show red, then the byte-identical
  restore green.
- **AC-3.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if importing `Data.Text.ShellEscape` into tsort fails to
elaborate. That is an elaborator WP, not this one.
