---
id: SPEC-DATA-TEXT-REGEX-MATCH-SPAN
title: "The regular-expression packages say whether a line matches, never where. Contract the leftmost longest match as a proved position and length, and the text of the first group if the matcher can give it"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: [SPEC-DATA-TEXT-BASIC-REGEX]
blocks: [APP-COREUTILS-EXPR]
github: null
origin: "Operator 2026-12-18: coreutils cycle 7, process slot. First client is examples/expr; tac -r reads the same answer. Steward measured GNU expr 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# Where a pattern matches

## Objective

A total function that gives the leftmost longest match of an expression in a
line, or says there is none, with a law that no match starts earlier and none
at that start is longer.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

`expr LINE : PATTERN` matches at the start of the line only. It prints the
length, or the first group's text when the pattern has a group.

| line, pattern | answer |
|---|---|
| `foobar`, `foo\|foobar` | 6 |
| `aXbX`, `.*X` | 4 |
| `abcd`, `abc$` | 0 |
| `abc`, `b` | 0 |

| line, pattern | first group |
|---|---|
| `foobar`, `\(foo\|foobar\)` | `foobar` |
| `aabb`, `\(a*\)\(a*b*\)` | `aa` |
| `ab`, `\(a\|ab\)\(b*\)` | `a` |
| `ab`, `\(a\|b\)*` | `b` (the last turn) |
| `aaa`, `\(a\|aa\)*` | `a` |
| `b`, `\(a\)*b` | empty |

- `basic_regex_search` (spec 50-stdlib/98) returns a `Bool`. The chapter states
  that the package returns no position, capture or longest occurrence.
- The third and fifth rows are not the longest first group, so GNU's group
  answer is not one simple rule. Measure more rows before stating one.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- One function that searches anywhere, and one anchored at the start or an
  argument that says so. Both see line and word edges as the search does.
- The cost stays linear in the line for a fixed expression at one start, and
  the chapter states the cost of the search over all starts.
- Out: more than the first group, back-references, and replacing text.

## Acceptance

- **AC-0 (Architect).** Rules the home, the names and the laws, and whether the
  first group is in this package. If the group needs a second engine beside the
  proved matcher, leave it out. `expr` then states that divergence.
- **AC-1.** The chapter states each law by public type and the package proves
  them: the span is a match, none starts earlier, none at that start is longer,
  and `None` means the search is `False`. CV and Architect review, then a
  Decision.
- **AC-2.** The seed and the test carry every row that AC-0 keeps. Two mutants,
  each red and then restored: the first match found is taken instead of the
  longest, and a later start is taken.

## Stop

Hand back if a law needs a new primitive or a kernel change, or if the answer
needs a change to the matcher's own contract.

Checks: 4 fired: the matcher's fixed-shape state holds no position, so AC-0
asks before anything is written. 8 fired: a length alone also passes on
patterns with one possible match, so `foo\|foobar` is a row.
