---
id: CAT-TEXT-SHELL-ESCAPE-LEADING-HASH-TILDE
title: "Data.Text.ShellEscape single-quotes a name that starts with # or ~ and holds an apostrophe, where GNU 9.7 double-quotes it. Allow either byte in first position in the double-quote test, in the spec, the seed and the package"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_74mahd050ft0n on 112a367b7, which moved ls and sha256sum onto the package. The Steward's fixed inputs for SPEC-TEXT-SHELL-ESCAPE-QUOTING swept one inserted byte in aXb and a'Xb only. Steward re-measured 2026-12-22. Steward-framed 2026-12-22."
---

# A leading `#` or `~` keeps double quotes

## Objective

`shell_escape_double` holds when an operand has an apostrophe, its first
byte is `#`, `~` or a byte of the existing double-quote set, and every later
byte is in the existing set. `ls`, `sha256sum`, `sum` and `base64` then
spell these names as GNU does.

## Fixed inputs (main `cb08c01d6`, GNU coreutils 9.7, `LC_ALL=C`)

| Name | GNU | Package today |
|---|---|---|
| `#a'` | `"#a'"` | `'#a'\'''` |
| `~/it's` | `"~/it's"` | `'~/it'\''s'` |
| `a'#b` | `'a'\''#b'` | the same |
| `#'a#` | `'#'\''a#'` | the same |

- The rule above matches `sha256sum` and `ls` on 126,386 names: every
  1-byte and 2-byte name, every 3- and 4-byte name over 14 special bytes,
  and 20,000 random longer ones. Today's rule misses 179. Both counts come
  from a Python transcription of the rule, not from Ken.
- The wrong rule is stated in four places: `spec/50-stdlib/87 §2`,
  `catalog/packages/Data/Text/ShellEscape.ken.md` (`shell_escape_double`,
  whose `double_unsafe` test ignores position), and one prose sentence each
  in `examples/ls/ls.ken.md` and `examples/sha256sum/sha256sum.ken.md`.
- `shell_escape_needs_quote`, `shell_escape_body` and all eleven law
  statements stay as they are. The proofs take the guard's value as an
  opaque `Bool`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

The four places above, the seed
`conformance/stdlib/text/seed-shell-escape-quoting.md`, and
`crates/ken-elaborator/tests/cat_data_text_shell_escape.rs`. One candidate,
because spec, seed and package must agree.

## Acceptance

- **AC-1.** The seed and the test carry the four rows above by value, plus
  `~'b` as `"~'b"`. The `aXb` and `a'Xb` sweeps are unchanged.
- **AC-2.** Two mutants of the package, each shown red and then restored:
  today's guard reddens the `#a'` and `~/it's` rows; allowing `#` and `~` at
  every position reddens the `a'#b` and `#'a#` rows.
- **AC-3.** CI green.

## Stop

Stop and report if a law statement would have to change.
