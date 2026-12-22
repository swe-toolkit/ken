---
id: APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE
title: "ls, sha256sum, sum and expand each quote diagnostic names with a private rule that disagrees with GNU 9.7, sum also refuses the --s, --sy and --sys abbreviations, and expand and sha256sum drop a failed release's host reason. Move all four onto Data.Text.ShellEscape, accept the abbreviations and print the reason"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: the cycle 2 depth turn moves landed tools onto the package their breadth turn motivated. SPEC-TEXT-SHELL-ESCAPE-QUOTING 38a1d7f73 landed the package. Adversary evt_480ngv89j4xgw (ls always quotes), evt_n7g2hp21rzwb (sum unquoted names, --sys exits 2), evt_24bzznjqcxzgk (private-rule divergences). Steward re-measured GNU 9.7 here 2026-12-20. Steward-framed 2026-12-20. Amended 2026-12-21: expand joins (Adversary evt_6anqdr8w8e17e, lone `{` and `}`; undisclosed `-N`), and the ReleaseFailed arm in expand and sha256sum carries Architect evt_187yjskrn01ba."
---

# Coreutils diagnostics onto Data.Text.ShellEscape

## Cuts

This WP lands in three cuts. Each carries the parts of the criteria below that
name its tools.

1. `ls`, `sha256sum` and `sum` onto the package: built and routed as
   `86c8a48f6`, landing right after `RT-FS-AUTHORITY-ROOT-OPEN` `60ea09a4d`.
   Do not rebuild it.
2. `expand`, from main: every `expand` row and arm below.
3. After cut 1 lands: the `ReleaseFailed` arm and its prose in `sha256sum`,
   and the `{`, `}` and `{}` rows in `sha256sum` and `sum`. Also three
   sentences of prose. `expand` says which operands take double quotes: add
   that the first octet may also be `#` or `~`. `unexpand` says the same:
   add "unless it also holds an invalid character". `unexpand`'s authoring
   finding on `ReadRangeFailed` is stale once
   `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` lands: correct it then.

## Objective

`examples/sha256sum`, `examples/sum`, `examples/ls` and `examples/expand`
quote every operand name in a diagnostic through `Data.Text.ShellEscape`,
and the private quoting functions in `ls.ken.md`, `sha256sum.ken.md` and
`expand.ken.md` are deleted. `examples/sum` accepts every unambiguous
abbreviation of `--sysv`.

`expand` and `sha256sum` also print a failed release's host reason. Their
`resource_reason` arm becomes `ResourceError.ReleaseFailed _ _ cause ↦
reason cause;` and the comment above it says that a host error and a failed
release carry the host's IOError. This is the Architect's tac and wc ruling
(`evt_187yjskrn01ba`), applied as BASE32 applies it to base32 and base64.
The arm is reviewed, not pinned: no CLI row can provoke a release failure
on the CI host. `env` renders the case as `Release failed`, a label that
claims nothing false, and stays out of scope.

## Two spellings, one package

GNU uses two spellings of the same quoting, and the package publishes the
parts for both. No package or spec change is in scope.

- **sha256sum, sum and expand** quote only when needed. They call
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
| `{` | `'{'` | `'{'` |
| `}` | `'}'` | `'}'` |
| `{}` | `'{}'` | `{}` |

Each diagnostic is `ls: cannot access NAME: No such file or directory`,
`sha256sum: NAME: No such file or directory` or
`sum: NAME: No such file or directory`. `expand -- NAME` prints
`expand: NAME: ...` and quotes exactly as sha256sum does; the Steward
measured `{`, `}`, `{}` and `a{` on both here, 2026-12-21. `expand -4 f`
on `a<HT>b<LF>` prints `a   b` and exits 0. `sum --s`, `--sy`, `--sys` and
`--sysv` all select System V and exit 0. `sum` itself prints names with no
quoting at all today. If a fixed input is false on the landed base, stop
and report the mismatch.

## Scope

`examples/ls/ls.ken.md`, `examples/sha256sum/sha256sum.ken.md`,
`examples/sum/sum.ken`, `examples/expand/expand.ken.md`, their READMEs
where a sentence states the quoting rule or the `-N` divergence, and the
four `crates/ken-cli/tests/cat_coreutils_{ls,sha256sum,sum,expand}.rs`
suites. A test whose read set changes gets its own fragment under
`scripts/ci-read-sets.d/`; never the shared TSV. Do not change the catalog,
the spec, the runtime or any other example.

## Acceptance

- **AC-1.** Each tool's suite gains rows for the four names in the table,
  plus `x'(` for ls and sha256sum. ls uses the composition in every
  diagnostic that quotes a name, not only `cannot access`. sha256sum,
  sum and expand also gain the `{`, `}` and `{}` rows. sum gains rows
  for `--s`, `--sy` and `--sys`, plus one row showing that an unknown long
  option still prints the usage line with the tool's present exit status
  (2, the README's named divergence).
- **AC-2.** Swapping ls onto bare `shell_escape_bytes` reddens the ls `abc`
  row. Restoring sum's unquoted name reddens the sum `a:b` row. Restoring
  expand's private quoter reddens the expand `{` row. Show each
  turning red, then show the byte-identical restore turning green again.
- **AC-3.** `ls.ken.md`, `sha256sum.ken.md` and `expand.ken.md` no longer
  define `quoted`, `single_quoted`, `needs_quotes` or `is_shell_special` or
  anything equivalent. A grep for these definitions in the four tools is
  empty. expand's authoring finding that no catalog function quotes a name
  is corrected. The existing GNU-parity rows stay green.
- **AC-3a.** `git grep 'ReleaseFailed _ _ _'` over `examples/expand` and
  `examples/sha256sum` is empty, and each tool's prose discloses that a
  failed release prints the host's reason, unmeasured against GNU. The
  expand README names `-N` (GNU's tab size, which the tool refuses with the
  usage line and exit 2) as a divergence.
- **AC-4.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if the package's public parts cannot produce ls's spelling
for a measured name, or if importing the package into a tool fails to
elaborate. Either one is a package or elaborator WP, not this one.
