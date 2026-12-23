---
id: APP-COREUTILS-RESOURCE-IO-ERROR-ADOPTION
title: "Eleven tools each carry a twelve-arm match from a ResourceError to its host error. Call Capability.System.ErrorText.resource_io_error instead, with no change in output"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [SPEC-SYSTEM-RESOURCE-IO-ERROR, APP-COREUTILS-ERROR-TEXT-ADOPTION]
blocks: []
github: null
origin: "Architect evt_7dahx9zmgh56d, reviewing APP-COREUTILS-ERROR-TEXT-ADOPTION; operator 2026-07-11: an idiom seen twice belongs in the language. Steward-framed 2026-12-23."
---

# Eleven tools use the shared resource error function

## Objective

Each tool below finds a resource error's host cause with
`resource_io_error`, and its own twelve-arm match is gone. Every message and
exit code stays the same.

## Fixed inputs (APP-COREUTILS-ERROR-TEXT-ADOPTION at `1884a1fd2`)

- `sum.ken` has the function itself, under the name `resource_reason`. Delete
  it and call the shared one.
- `base32`, `base64`, `du`, `expand`, `sha256sum`, `sort`, `tac`, `tee`,
  `unexpand` and `wc` give the text directly, with `Unrecognized error` in the
  ten arms that have no cause. Each keeps its own function, which becomes a
  match on `Some` and `None`.
- `resource_io_error` returns the cause for `ResourceHostIO` and
  `ReleaseFailed`, as all eleven do today.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

The eleven example files and their tests, only where a test names the removed
function. **Out:** `env`, `timeout` and `tsort`, whose matches have another
fallback or release rule. `cat` was out while `APP-COREUTILS-CAT-DROP-IN`
changed the same file; since that landed it is in, as the twelfth tool.

## Acceptance

- **AC-1.** No file in the list names `ResourceError.MappingLimit`. The words
  for a missing cause are unchanged in each tool.
- **AC-2.** The existing error rows of all eleven tools pass unchanged. A tool
  with no row for a read or open failure gets one, compared with GNU.
- **AC-3.** Changing one tool's `None` text turns a row of that tool red. If no
  program can reach `None` in a tool, say so and name what was tried.

## Stop

Hand back if a tool's output would change.

Checks: 3 fired: searched `examples/` at `1884a1fd2`; fourteen files have the
twelve-arm match, eleven in scope and three with a different rule.
