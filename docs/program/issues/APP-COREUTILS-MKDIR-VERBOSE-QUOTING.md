---
id: APP-COREUTILS-MKDIR-VERBOSE-QUOTING
title: "mkdir -v prints a name such as it's* in the wrong quotes and exits 0. Use the catalog's quoting function"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-SHELL-QUOTE-ADOPTION]
blocks: []
github: null
origin: "Architect evt_1zv7ffcay6nr1, found while reviewing SHELL-QUOTE-ADOPTION. Steward-framed 2026-12-24."
---

# mkdir -v quotes a name as GNU does

## Objective

Every line of `mkdir -v` names the directory as GNU `mkdir` 9.7 does.

## Fixed inputs (the Architect's measurement)

`examples/mkdir/mkdir.ken.md` has its own quoting: `shell_quoted`,
`double_quotable` and `in_single`. It allows double quotes unless the name holds
one of `"`, `$`, `\`, `` ` ``, `!` or a control octet. GNU allows them only for a
fixed set of octets, as `Data.Text.ShellEscape` does.

| Name | GNU 9.7 | `mkdir -v` |
|---|---|---|
| `it's*` | `'it'\''s*'` | `"it's*"` |
| `it's(b` | `'it'\''s(b'` | `"it's(b"` |
| `it's a` | `"it's a"` | `"it's a"` |

The error messages use another style and are right.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `mkdir` calls `shell_escape_always_bytes` and holds no quoting of its
  own. The three names above are rows with GNU's answers; the first two fail on
  the base. Every existing row is unchanged.
- **AC-2.** CI is green.

## Stop

An existing row changes.

Checks: 8 fired: the third name prints the same under both rules, so the first
two are the rows that tell them apart.
