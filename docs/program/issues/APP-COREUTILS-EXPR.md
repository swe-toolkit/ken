---
id: APP-COREUTILS-EXPR
title: "Add expr: arithmetic on integers of any size, comparison, and pattern matching from the command line. First tool to use where a pattern matches"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-REGEX-MATCH-SPAN]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 7, process slot. Steward measured GNU expr 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# expr

## Objective

A new literate tool, `examples/expr/expr.ken.md`, that evaluates the
expression in its operands, prints the result and reports it as an exit
status, as GNU `expr` does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

Operators, loosest first: `|`; `&`; `< <= = != >= >`; `+ -`; `* / %`; `:`;
then `match`, `substr`, `index`, `length` and parentheses. All associate to the
left. `+ TOKEN` reads a keyword as a string.

| operands | stdout | exit |
|---|---|---|
| `3 + 4 '*' 2`; `10 - 3 - 2` | `11`; `5` | 0 |
| `7 / -2`; `-7 % 3` | `-3`; `-1` | 0 |
| `99999999999999999999 '*' 99999999999999999999` | the exact product | 0 |
| `010 + 1`; `5 = 05` | `11`; `1` | 0 |
| `10 '<' 9`; `a10 '<' a9` | `0`; `1` (integers, else bytes) | 1; 0 |
| `0`; `00`; `-0`; `''` | the operand | 1 |
| `1 '\|' 1 / 0`; `0 '&' 1 / 0` | `1`; `0` (not evaluated) | 0; 1 |
| `0 '\|' ''`; `0 '\|' 00` | `0` | 1 |
| `abc : 'a.c'`; `abc : b` | `3`; `0` | 0; 1 |
| `substr abcdef 2 3`; `substr abc 0 2` | `bcd`; empty | 0; 1 |
| `index abcdef xd`; `length abc` | `4`; `3` | 0 |
| `length + length`; `+ match` | `6`; `match` | 0 |
| `-- -5 + 3` | `-2` | 0 |

| operands | stderr after `expr: `, exit 2 |
|---|---|
| `1 + a`; `' 1' + 1`; `+1 + 1` | `non-integer argument` |
| `7 / 0`; `5 % 0` | `division by zero` |
| `1 +` | `syntax error: missing argument after '+'` |
| `1 2` | `syntax error: unexpected argument '2'` |
| `'(' 1` | `syntax error: expecting ')' after '1'` |
| `')'` | `syntax error: unexpected ')'` |
| `abc : '\(a'` | `Unmatched ( or \(` |
| none | `missing operand`, then the `Try` line |

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- Out: locale collation, `--help` and `--version` text.
- **A stated divergence:** a pattern with a group is refused, exit 2, where GNU
  prints the group's text (`abc : 'a\(.\)c'` gives `b`). The package gives a
  span only (Architect `evt_41ydqnye3p9kf`). Parse first, so that a bad pattern
  keeps its own reason, then ask `basic_regex_has_group`. A back-reference is
  refused with the package's reason.
- **Three more stated divergences**, each with its own row (Steward,
  2026-12-24): a repeat count above 255 is refused with `Regular expression too
  big`, where GNU's bound is 32767; a pipe whose reader has gone gives `write
  error: Broken pipe` and exit 3, where SIGPIPE ends GNU; and with standard
  output closed the tool exits with the value's status, where GNU reports a
  write error and exits 3.
- `:` and `match` call `basic_regex_match_span (at_line_start r) line`.
- The tool holds no matching code and no integer reader of its own.

## Acceptance

- **AC-1.** Every row above equals GNU in stdout, stderr and exit status, and a
  row shows the refusal of a group.
- **AC-2.** Evaluation is a total function on the operand list, with its own
  proof that an empty result or a run of zeros, with or without a `-` before
  it, exits 1, and that nothing else does.
- **AC-3.** Two mutants, each red and then restored: `-` associates to the
  right, and the right side of `|` is always evaluated.

## Stop

A row needs a host operation that Ken lacks. Report it.

Checks: 9 fired: the short-circuit rows divide by zero on the skipped side, so
a tool that evaluates both sides fails them.
