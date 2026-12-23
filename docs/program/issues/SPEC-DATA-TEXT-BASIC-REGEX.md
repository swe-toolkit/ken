---
id: SPEC-DATA-TEXT-BASIC-REGEX
title: "No catalog function reads a regular expression from text. Contract a parser for POSIX basic regular expressions over bytes, with GNU's errors, that produces the expression the proved matcher runs"
status: merged
owner: spec
size: M
tier: T2
gate: architect
depends_on: [SPEC-FORMAL-LANGUAGES-LINEAR-MATCHER]
blocks: [APP-COREUTILS-CSPLIT]
github: null
origin: "Operator 2026-12-18: coreutils cycle 7, text slot. The first client is examples/csplit; nl -b p, expr and tac -r read the same syntax. Steward measured GNU csplit 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# Basic regular expressions

## Objective

One total function from a pattern's bytes to an expression for the proved
matcher, or to a named error, and a law for each form that says which lines it
matches.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

Each row is `csplit in '%PATTERN%'` on a line without its newline.

| form | pattern, line | result |
|---|---|---|
| repetition | `^a\+$` `aa`; `^a\?$` `a`; `^a**$` `aaa` | match |
| plain signs | `^a+$` `a+`; `^\{$` `{` | match |
| intervals | `^a\{2,3\}$` `aaa`; `^a\{,2\}$` `aa`; `^a\{2,\}$` `aaaaa` | match |
| interval, too many | `^a\{2,3\}$` `aaaa` | no match |
| `*` with nothing before it | `^*a$` `*a`; `^\(*a\)$` `*a` | match: a plain `*` |
| anchors inside | `^a^b$` `a^b`; `^a$b$` `a$b` | match: plain signs |
| anchors in a group or branch | `\(^a\)` `a`; `a\|^b` `b` | match: anchors |
| sets | `^[]a]$` `]`; `^[a-]$` `-`; `^[a\]$` `\` | match |
| sets | `^[^]a]$` `]`; `^[z-a]$` `b` | no match |
| classes | `^[[:digit:]]$` `7`; `[[.a.]]` `a`; `[[=a=]]` `a` | match |
| GNU letters | `^\w$` `_`; `^\W$` `.`; `^\s$` tab; `\<ab\>` `x.ab.y` | match |
| GNU letters | `\bab\b` `xab` | no match |
| any byte | `^.$` byte 255 | match |
| any byte | `^.$` two bytes; `^a.b$` `a`, byte 0, `b` | no match |
| other escapes | `^\q$` `q`; `^\n$` `n` | match |
| back-reference | `^\(a\)\1$` `aa` | match |

| pattern | error |
|---|---|
| `\(a` | `Unmatched ( or \(` |
| `a\)` | `Unmatched ) or \)` |
| `a\{`, `a\{1` | `Unmatched \{` |
| `a\{3,2\}` | `Invalid content of \{\}` |
| `a\{99999\}` | `Regular expression too big` |
| `[a` | `Unmatched [, [^, [:, [., or [=` |
| `[[:foo:]]` | `Invalid character class name` |
| `a\` | `Trailing backslash` |

- A back-reference is not a regular language. The parser refuses one with its
  own error, and the client states the divergence.
- The largest interval is 255 and the largest pattern 4,096 bytes, both refused
  before anything of that size is built.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- The next free chapter in `spec/50-stdlib/`, one package under `Data/Text`,
  one seed under `conformance/stdlib/text/`, and one test with its own read-set
  row.
- Out: extended syntax, captures, case folding, locales, and the tool.

## Acceptance

- **AC-0 (Architect).** Ruled in `evt_2bsxxnbc09ney`, corrected by
  `evt_3e5qskgjs8hcm`: after a word edge or an anchor written directly, a
  repetition sign is a plain character, and there is no repeated-edge error.
  It rules the home, the names, the error type, how anchors and word edges
  reach a matcher that sees only symbols, and six laws. One of them: a pattern
  with no special byte matches exactly the lines that contain it.
- **AC-1.** The chapter states the function and each law by public type, and
  the package proves them. CV and Architect review, then a Decision.
- **AC-2.** The seed and the test carry every row. Two mutants, each red and
  then restored: a leading `*` read as repetition, and `[]a]` closed at its
  first `]`. Two more come from the ruling: a gap allowed more than once, and
  an edge pushed as an ordinary symbol.

## Stop

Hand back if a law needs a new primitive or a kernel change, or if word edges
cannot be expressed without changing the matcher's contract.

Checks: 4 fired: the matcher it targets is the package this depends on. 9
fired: anchors were run at the start, inside, in a group and in a branch, since
each reads differently.
