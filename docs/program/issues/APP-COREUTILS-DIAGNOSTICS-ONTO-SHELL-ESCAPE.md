---
id: APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE
title: "ls, sha256sum and sum each quote diagnostic names with a private rule that disagrees with GNU 9.7, and sum also refuses the --s, --sy and --sys abbreviations. Move all three onto Data.Text.ShellEscape and accept the abbreviations"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: the cycle 2 depth turn moves landed tools onto the package their breadth turn motivated. SPEC-TEXT-SHELL-ESCAPE-QUOTING 38a1d7f73 landed the package. Adversary evt_480ngv89j4xgw (ls always quotes), evt_n7g2hp21rzwb (sum unquoted names, --sys exits 2), evt_24bzznjqcxzgk (private-rule divergences). Steward re-measured GNU 9.7 here 2026-12-20. Steward-framed 2026-12-20."
---

# Coreutils diagnostics onto Data.Text.ShellEscape

## Objective

`examples/sha256sum`, `examples/sum` and `examples/ls` quote every operand
name in a diagnostic through `Data.Text.ShellEscape`, and the private
quoting functions in `ls.ken.md` and `sha256sum.ken.md` are deleted.
`examples/sum` accepts every unambiguous abbreviation of `--sysv`.

## Two spellings, one package

GNU uses two spellings of the same quoting, and the package publishes the
parts for both. No package or spec change is in scope.

- **sha256sum and sum** quote only when needed. They call
  `shell_escape_bytes` unchanged.
- **ls** quotes every name, including names that sha256sum prints bare. ls
  builds that spelling from the public parts. When `shell_escape_double xs`
  holds, it prints `"` + xs + `"`. Otherwise it prints `'` followed by
  `shell_escape_body False xs`. The Adversary checked this rule by hand
  against GNU ls on abc, a:b, it's, a':b, and on x'(, x'{, x'#, x'~, x'=, x'*
  and x'& each followed by 0xC3 0xA9. It matched every time. The composition
  stays in ls. Adding an always-quote entry point to the package would be a
  Spec WP and is not part of this one. If the Architect rules it necessary,
  stop and report.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`, nonexistent NAME)

| NAME | `ls -- NAME` | `sha256sum -- NAME` and `sum -- NAME` |
|---|---|---|
| `abc` | `'abc'` | `abc` |
| `a#` | `'a#'` | `a#` |
| `a:b` | `'a:b'` | `'a:b'` |
| `it's` | `"it's"` | `"it's"` |

Each diagnostic is `ls: cannot access NAME: No such file or directory`,
`sha256sum: NAME: No such file or directory` or
`sum: NAME: No such file or directory`. `sum --s`, `--sy`, `--sys` and
`--sysv` all select System V and exit 0. `sum` itself prints names with no
quoting at all today. If a fixed input is false on the landed base, stop
and report the mismatch.

## Scope

`examples/ls/ls.ken.md`, `examples/sha256sum/sha256sum.ken.md`,
`examples/sum/sum.ken`, their READMEs where a sentence states the quoting
rule, and the three `crates/ken-cli/tests/cat_coreutils_{ls,sha256sum,sum}.rs`
suites. A test whose read set changes gets its own fragment under
`scripts/ci-read-sets.d/`; never the shared TSV. Do not change the catalog,
the spec, the runtime or any other example.

## Acceptance

- **AC-1.** Each tool's suite gains rows for the four names in the table,
  plus `x'(` for ls and sha256sum. ls uses the composition in every
  diagnostic that quotes a name, not only `cannot access`. sum gains rows
  for `--s`, `--sy` and `--sys`, plus one row showing that an unknown long
  option still prints the usage line with the tool's present exit status
  (2, the README's named divergence).
- **AC-2.** Swapping ls onto bare `shell_escape_bytes` reddens the ls `abc`
  row. Restoring sum's unquoted name reddens the sum `a:b` row. Show each
  turning red, then show the byte-identical restore turning green again.
- **AC-3.** `ls.ken.md` and `sha256sum.ken.md` no longer define `quoted`,
  `single_quoted`, `needs_quotes` or `is_shell_special` or anything
  equivalent. A grep for these definitions in the three tools is empty.
  The existing GNU-parity rows stay green.
- **AC-4.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if the package's public parts cannot produce ls's spelling
for a measured name, or if importing the package into a tool fails to
elaborate. Either one is a package or elaborator WP, not this one.
