---
id: SPEC-DATA-TEXT-SHELL-ESCAPE-OPERAND
title: "printf's %q has no catalog function: the contract names the operand quoter, which quotes every operand, and the shell-escape quoter also quotes a bare colon. Add the variant that leaves a colon bare, and correct the printf chapter"
status: merged
owner: spec
size: S
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-PRINTF-FORMAT, SPEC-TEXT-SHELL-ESCAPE-QUOTING]
blocks: []
github: null
origin: "Adversary evt_7sqh7ean6agj4, on SPEC-DATA-TEXT-PRINTF-FORMAT. The client is examples/printf (operator 2026-12-18, coreutils cycle 6). Steward-framed 2026-12-22."
---

# Shell-escape quoting for an operand

## Objective

`Data.Text.ShellEscape` exports a function whose output equals GNU
`printf '%q'` in the C locale, and chapter 97 names it.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

| operand | GNU `%q` | `quote_operand_bytes` | `shell_escape_bytes` |
|---|---|---|---|
| `abc` | `abc` | `'abc'` | `abc` |
| `a:b` | `a:b` | `'a:b'` | `'a:b'` |
| `:` | `:` | `':'` | `':'` |
| `it's:x` | `"it's:x"` | `'it\'s:x'` | `"it's:x"` |
| `a:b c` | `'a:b c'` | `'a:b c'` | `'a:b c'` |

- **Chapter 97 is wrong.** It says `%q` uses `quote_operand_bytes`, and links
  chapter 87, which does not define that function.
- **The rule.** Run chapter 87's needs-quote test without `:`. If the operand
  needs no quotes, return it unchanged. Otherwise return
  `shell_escape_list` of it. A Python model of this rule equals GNU on 13,354
  distinct texts. The same model with `:` kept, which is chapter 87's rule,
  differs on 332.
- **`shell_escape_bytes` does not change.** GNU's error lines do quote a bare
  colon: `ls: cannot access 'a:b'`. Every tool that uses it keeps its output.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

Chapters 87 and 97, `catalog/packages/Data/Text/ShellEscape.ken.md`,
`conformance/stdlib/text/seed-shell-escape-quoting.md` and
`crates/ken-elaborator/tests/cat_data_text_shell_escape.rs`. The author picks
the names. `examples/printf` is its own package.

## Acceptance

- **AC-1.** Chapter 87 states the function and two laws, and the package
  proves both: an operand that needs no quotes without counting `:` is
  returned unchanged, and any other operand renders as `shell_escape_list`
  renders it. No new trust. The eleven existing laws are unchanged.
- **AC-2.** Chapter 97 names and links the new function for `%q`.
- **AC-3.** The seed and the test carry every GNU value above, plus the empty
  operand, `#a`, `{` and an operand with a tab. Two mutants, each red on a
  named row and then restored: count `:` as needing quotes, and define the
  function as `quote_operand_bytes`. CI is green.

## Stop

Hand back if a law needs a new primitive, or an existing law must change.

Checks: 3 fired: `%q` appears in no other chapter, seed or test. 7 fired: the
rule was compared with GNU as written here. 8 fired: `a:b` separates the new
function from both existing ones.
