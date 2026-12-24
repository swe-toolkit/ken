---
id: APP-COREUTILS-SHELL-QUOTE-ADOPTION
title: "Nine coreutils examples carry the same function that quotes a name in every case. Put it in ShellEscape with its laws and use it"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-MV, APP-COREUTILS-SPLIT, APP-COREUTILS-STAT, APP-COREUTILS-CSPLIT]
blocks: []
github: null
origin: "Authoring finding of APP-COREUTILS-CSPLIT, evt_5bha4weaj5m43. Operator 2026-07-11: an idiom seen twice belongs in the language's own support. Steward-framed 2026-12-23."
---

# One function that always quotes a name

## Objective

`Data.Text.ShellEscape` offers the form that GNU tools use in a message that
always quotes: single quotes, or double quotes where the name needs them. The
tools call it.

## Fixed inputs (the tree with SPLIT, STAT and MV)

- `csplit`, `du`, `mv`, `split`, `stat`, `tac` and `wc` each define
  `quoted : Bytes → Bytes` as the same choice between `shell_escape_double` and
  `shell_escape_body`. `ls` makes that choice too, in `shown`,
  and `uniq` has a copy of its own.
- `shell_escape_bytes` and `shell_escape_operand_bytes` quote only when the name
  needs it, so neither can stand in.
- `basename`, `dirname`, `env`, `numfmt` and `timeout` have a function of the
  same name that does something else. They stay out.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The new function is stated by laws of the same kind as its two
  siblings: when it gives double quotes, when single, and that where
  `shell_escape_bytes` quotes, the two agree. The package adds no axiom.
- **AC-2.** The nine tools call it and hold no copy. Every existing row of
  each tool is unchanged.
- `spec/50-stdlib/87-shell-escape-quoting.md` lists the function and its laws,
  with one conformance seed, in the same candidate (`evt_5q318d599na5r`).
- **AC-3.** Exchanging the two quote forms reddens a named row.

## Stop

A tool's output changes on a row that agrees with GNU today.

Checks: 3 fired: all twelve functions named `quoted` in `examples/` were read;
seven are the same function. A search for `shell_escape_double` found `ls`.
